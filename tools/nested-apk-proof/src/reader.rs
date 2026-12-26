//! Private read-only protocol for feeding the official APK Signature verifier.
use droidbridge::{install_metadata::{InstallMetadata, asset_only_extent}, nested_apk::NestedApk, packaged_assets::{AssetArchive, AssetFile}};
use std::{
    collections::BTreeMap,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    process::ExitCode,
};

const MAX_REQUEST: usize = 128 * 1024;
const MAX_ASSET_HANDLES: usize = 4;
const MAX_PATH_BYTES: usize = 1024;

fn private_issue(stage: &'static str, error: io::Error) -> io::Error {
    // Only fixed diagnostics are emitted; local paths and payload are never shown.
    let message = error.to_string();
    let reason = match message.as_str() {
        "nested APK Deflate checkpoints exceed replay span limit" => "checkpoint span limit",
        "nested APK checkpoint count limit" => "checkpoint count limit",
        "nested APK index replay budget exceeded" => "replay work limit",
        "raw Deflate decoder made no progress" => "Deflate made no progress",
        "truncated or invalid raw Deflate stream" => "invalid Deflate stream",
        "nested APK expanded size, Deflate end, or CRC does not match" => "length/end/CRC mismatch",
        "nested APK compressed extent is truncated" => "truncated compressed extent",
        "nested APK exceeds its declared expanded extent" => "expanded extent mismatch",
        "indexed nested APK finished early" => "indexed stream ended early",
        "indexed nested APK read produced wrong extent" => "indexed read size mismatch",
        "could not apply raw Deflate restart bits" => "restart bit state unusable",
        "could not apply raw Deflate restart window" => "restart window unusable",
        "could not capture raw Deflate restart window" => "restart window unavailable",
        "requested APK range exceeds bounds" => "request exceeds indexed extent",
        _ => "integrity, bounds, or I/O",
    };
    io::Error::new(error.kind(), format!("{stage}: {reason}"))
}

fn value_error() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "unsupported asset broker request")
}

fn get<const N: usize>(rx: &mut impl Read) -> io::Result<[u8; N]> {
    let mut data = [0; N];
    rx.read_exact(&mut data)?;
    Ok(data)
}

fn path(rx: &mut impl Read) -> io::Result<String> {
    let len = u16::from_be_bytes(get(rx)?) as usize;
    if len > MAX_PATH_BYTES { return Err(value_error()); }
    let mut bytes = vec![0; len];
    rx.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| value_error())
}

fn asset_io<T>(result: io::Result<T>) -> io::Result<T> {
    result.map_err(|e| private_issue("verified APK asset index or read", e))
}

fn serve_assets(view: NestedApk, rx: &mut impl Read, tx: &mut impl Write) -> io::Result<()> {
    let size = view.len();
    let catalog = asset_io(AssetArchive::from_verified_view(view, size))?;
    tx.write_all(b"DDBAST01")?;
    tx.write_all(&(catalog.file_count() as u32).to_be_bytes())?;
    tx.flush()?;
    let mut assets: BTreeMap<u32, AssetFile<NestedApk>> = BTreeMap::new();
    let mut next_handle = 1u32;
    let mut buffer = vec![0; MAX_REQUEST];
    loop {
        let mut opcode = [0];
        if rx.read(&mut opcode)? == 0 { return Ok(()); }
        match opcode[0] {
            1 => {
                let name = path(rx)?;
                if assets.len() >= MAX_ASSET_HANDLES { return Err(value_error()); }
                match catalog.open(&name) {
                    Ok(asset) => {
                        let handle = next_handle;
                        next_handle = next_handle.checked_add(1).ok_or_else(value_error)?;
                        tx.write_all(&handle.to_be_bytes())?;
                        tx.write_all(&asset.len().to_be_bytes())?;
                        assets.insert(handle, asset);
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => tx.write_all(&0u32.to_be_bytes())?,
                    Err(e) => return Err(private_issue("verified APK asset open", e)),
                }
            }
            2 => {
                let handle = u32::from_be_bytes(get(rx)?);
                let offset = u64::from_be_bytes(get(rx)?);
                let length = u32::from_be_bytes(get(rx)?) as usize;
                if length > MAX_REQUEST { return Err(value_error()); }
                let asset = assets.get_mut(&handle).ok_or_else(value_error)?;
                let read = asset_io(asset.read_at(offset, &mut buffer[..length]))?;
                tx.write_all(&(read as u32).to_be_bytes())?;
                tx.write_all(&buffer[..read])?;
            }
            3 => {
                let handle = u32::from_be_bytes(get(rx)?);
                assets.remove(&handle).ok_or_else(value_error)?;
                tx.write_all(&[1])?;
            }
            6 => {
                let handle = u32::from_be_bytes(get(rx)?);
                let inner = if handle == 0 { 0 } else {
                    assets.get(&handle).ok_or_else(value_error)?.replayed_bytes()
                };
                let outer = asset_io(catalog.observe_source(|source| source.budget().replayed_bytes))?;
                tx.write_all(&outer.to_be_bytes())?;
                tx.write_all(&inner.to_be_bytes())?;
            }
            5 => {
                let name = path(rx)?;
                match catalog.file_profile(&name) {
                    Ok((size, compressed)) => {
                        tx.write_all(&size.to_be_bytes())?;
                        tx.write_all(&compressed.to_be_bytes())?;
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => tx.write_all(&u64::MAX.to_be_bytes())?,
                    Err(e) => return Err(private_issue("verified APK asset profile", e)),
                }
            }
            4 => {
                let name = path(rx)?;
                match catalog.list(&name) {
                    Ok(names) => {
                        tx.write_all(&(names.len() as u32).to_be_bytes())?;
                        for name in names {
                            tx.write_all(&(name.len() as u16).to_be_bytes())?;
                            tx.write_all(name.as_bytes())?;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => tx.write_all(&u32::MAX.to_be_bytes())?,
                    Err(e) => return Err(private_issue("verified APK asset list", e)),
                }
            }
            _ => return Err(value_error()),
        }
        tx.flush()?;
    }
}

fn run() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [bundle, member] = args.as_slice() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "expected bundle and exact member"));
    };
    let member = member.to_str().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid member name"))?;
    let mut view = NestedApk::open(&PathBuf::from(bundle), member)
        .map_err(|e| private_issue("nested APK validation or index construction", e))?;
    let stats = view.budget();
    let mut rx = BufReader::new(io::stdin().lock());
    let mut tx = BufWriter::new(io::stdout().lock());
    tx.write_all(b"DDBAPK01")?;
    tx.write_all(&view.len().to_be_bytes())?;
    tx.write_all(&view.compressed_len().to_be_bytes())?;
    tx.write_all(&(stats.checkpoints as u32).to_be_bytes())?;
    tx.write_all(&(stats.retained_payload_bytes as u32).to_be_bytes())?;
    tx.flush()?;
    let mut buffer = vec![0; MAX_REQUEST];
    let mut metadata_sent = false;
    let mut role_sent = false;
    loop {
        let mut request = [0; 12];
        if rx.read(&mut request[..1])? == 0 {
            let stats = view.budget();
            eprintln!(
                "DDB read-only indexed APK delivery: replay_bytes={} resident_payload_bytes={} expanded_disk_bytes={}",
                stats.replayed_bytes, stats.retained_payload_bytes, stats.expanded_disk_bytes,
            );
            return Ok(());
        }
        rx.read_exact(&mut request[1..])?;
        let offset = u64::from_be_bytes(request[..8].try_into().expect("known offset field"));
        let amount = u32::from_be_bytes(request[8..].try_into().expect("known length field")) as usize;
        // The trusted verifier owns this pipe. Only after it authenticates
        // all selected APKs does it irreversibly switch the last view to
        // asset mode; callers of the asset service never get raw APK reads.
        if offset == u64::MAX && amount == 0 {
            return serve_assets(view, &mut rx, &mut tx);
        }
        if offset == u64::MAX - 2 && amount == 0 {
            if metadata_sent || role_sent { return Err(value_error()); }
            role_sent = true;
            let len = view.len();
            let expanded = asset_only_extent(&mut view, len)
                .map_err(|e| private_issue("verified asset-only member classification", e))?;
            tx.write_all(b"DDBROLE1")?;
            tx.write_all(&expanded.unwrap_or(0).to_be_bytes())?;
            tx.flush()?;
            continue;
        }
        if offset == u64::MAX - 1 && amount == 0 {
            if metadata_sent { return Err(value_error()); }
            metadata_sent = true;
            let len = view.len();
            let metadata = InstallMetadata::read(&mut view, len)
                .map_err(|e| private_issue("verified APK install metadata", e))?;
            tx.write_all(b"DDBID001")?;
            tx.write_all(&(metadata.manifest.len() as u32).to_be_bytes())?;
            tx.write_all(&metadata.manifest)?;
            tx.write_all(&[metadata.abis.len() as u8])?;
            for abi in metadata.abis {
                tx.write_all(&[abi.len() as u8])?;
                tx.write_all(abi.as_bytes())?;
            }
            tx.flush()?;
            continue;
        }
        if metadata_sent || amount == 0 || amount > MAX_REQUEST || offset.checked_add(amount as u64).is_none_or(|end| end > view.len()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "requested APK range exceeds bounds"));
        }
        view.seek(SeekFrom::Start(offset)).map_err(|e| private_issue("nested APK seek", e))?;
        view.read_exact(&mut buffer[..amount]).map_err(|e| private_issue("nested APK indexed read", e))?;
        tx.write_all(&buffer[..amount])?;
        tx.flush()?;
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("DDB nested APK reader refused: {error}.");
            ExitCode::FAILURE
        }
    }
}
