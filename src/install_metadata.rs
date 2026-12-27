//! Bounded metadata from the exact same indexed APK view the installer signed.
use crate::{
    archive::{Archive, MAX_PACKAGE_READ},
    invalid, supported_elf, Abi,
};
use std::{
    collections::BTreeSet,
    io::{self, Read, Seek},
};

const MAX_MANIFEST: u64 = 1024 * 1024;
const MAX_NATIVE: usize = 512;

pub struct InstallMetadata {
    pub manifest: Vec<u8>,
    pub abis: BTreeSet<&'static str>,
}

impl InstallMetadata {
    /// This is only for the trusted verifier's private pipe. The caller verifies
    /// official APK signatures over this same immutable source before reading it.
    pub fn read<R: Read + Seek>(source: R, length: u64) -> io::Result<Self> {
        let mut archive = Archive::open(source, length, MAX_PACKAGE_READ)?;
        let manifest = archive
            .entries
            .iter()
            .find(|entry| entry.name == "AndroidManifest.xml" && !entry.directory)
            .cloned()
            .ok_or_else(|| invalid("missing APK manifest"))?;
        let manifest = archive.bounded_bytes(&manifest, MAX_MANIFEST)?;
        if manifest.is_empty() {
            return Err(invalid("empty APK manifest"));
        }
        let mut abis = BTreeSet::new();
        let mut count = 0;
        for entry in archive.entries.clone() {
            if entry.directory || !entry.name.starts_with("lib/") || !entry.name.ends_with(".so") {
                continue;
            }
            count += 1;
            if count > MAX_NATIVE {
                return Err(invalid("too many native APK members"));
            }
            let (_, tail) = entry.name.split_once('/').ok_or_else(|| invalid("native entry path"))?;
            let (abi, file) = tail.split_once('/').ok_or_else(|| invalid("native entry ABI"))?;
            let abi = Abi::parse(abi)
                .filter(|found| found.name() == abi)
                .ok_or_else(|| invalid("unsupported native entry ABI"))?;
            if file.len() <= 3
                || file.contains('/')
                || !supported_elf(&archive.prefix(&entry)?, abi, true)
            {
                return Err(invalid("native entry disagrees with the advertised ABI"));
            }
            abis.insert(abi.name());
        }
        Ok(Self { manifest, abis })
    }
}

/// A positive extent means the exact verified member contains only a bounded
/// manifest, optional signing records, pinned empty resource table, and assets. No code or
/// arbitrary non-asset records are admitted under the larger split budget.
/// The caller must still verify signing and the selected manifest role.
pub fn asset_only_extent<R: Read + Seek>(source: R, length: u64) -> io::Result<Option<u64>> {
    const ASSET_MAX: u64 = 128 * 1024 * 1024;
    const EXPANDED_MAX: u64 = 1792 * 1024 * 1024;
    // Exact empty resources table emitted by the pinned SDK aapt2.
    const EMPTY_TABLE: [u8; 40] = [
        2,0,12,0,40,0,0,0,0,0,0,0,1,0,28,0,28,0,0,0,0,0,0,0,
        0,0,0,0,0,1,0,0,28,0,0,0,0,0,0,0,
    ];
    let mut archive = Archive::open(source, length, MAX_PACKAGE_READ)?;
    if archive.entries.len() > 10_000 { return Ok(None); }
    let mut manifest = false;
    let mut assets = false;
    let mut sum = 0u64;
    for entry in archive.entries.clone() {
        sum = match sum.checked_add(entry.size) {
            Some(n) if n <= EXPANDED_MAX => n,
            _ => return Ok(None),
        };
        if entry.name == "AndroidManifest.xml" && !entry.directory && (1..=MAX_MANIFEST).contains(&entry.size) {
            manifest = true;
        } else if entry.name == "resources.arsc" && !entry.directory && entry.size == 40 {
            if archive.bounded_bytes(&entry, 40)? != EMPTY_TABLE { return Ok(None); }
        } else if !entry.directory && matches!(
            entry.name.as_str(),
            "META-INF/MANIFEST.MF" | "META-INF/BNDLTOOL.SF" | "META-INF/BNDLTOOL.RSA" | "stamp-cert-sha256"
        ) {
            // Never routed as assets. The caller independently verifies v2/v3.
            let limit = if entry.name == "stamp-cert-sha256" { 32 } else { MAX_MANIFEST };
            if !(1..=limit).contains(&entry.size) { return Ok(None); }
            continue;
        } else if entry.name.starts_with("assets/") && (entry.size <= ASSET_MAX
            || (!entry.deflated && entry.size <= 2 * ASSET_MAX)) {
            let name = entry.name.trim_end_matches('/').to_ascii_lowercase();
            if [".so", ".dex", ".class", ".apk", ".jar"].iter().any(|suffix| name.ends_with(suffix)) {
                return Ok(None);
            }
            assets |= !entry.directory;
        } else {
            return Ok(None);
        }
    }
    Ok((manifest && assets && sum > 0).then_some(sum))
}
