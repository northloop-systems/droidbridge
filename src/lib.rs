mod archive;
#[cfg(feature = "nested-apk-stream")]
pub mod install_metadata;
#[cfg(feature = "nested-apk-stream")]
mod seekable_deflate;
#[cfg(feature = "nested-apk-stream")]
pub mod nested_apk;
#[cfg(feature = "nested-apk-stream")]
pub mod packaged_assets;
pub mod jni;
pub mod translation;

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::OpenOptions,
    io::{self, Cursor, Read, Seek},
    os::{fd::AsRawFd, unix::fs::{MetadataExt, OpenOptionsExt}},
    path::Path,
};

use archive::{Archive, Entry, MAX_INNER_READ, MAX_PACKAGE_READ};

const MAX_INNER_APKS: usize = 48;
const MAX_INNER_APK: u64 = 64 * 1024 * 1024;
const MAX_NESTED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_NATIVE_LIBRARIES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Abi {
    X86_64,
    Arm64,
    X86,
    Arm,
    RiscV64,
}

impl Abi {
    pub fn name(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Arm64 => "arm64-v8a",
            Self::X86 => "x86",
            Self::Arm => "armeabi-v7a",
            Self::RiscV64 => "riscv64",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "x86_64" => Some(Self::X86_64),
            "arm64-v8a" => Some(Self::Arm64),
            "x86" => Some(Self::X86),
            "armeabi" | "armeabi-v7a" => Some(Self::Arm),
            "riscv64" => Some(Self::RiscV64),
            _ => None,
        }
    }

    fn machine(self) -> (u8, u16) {
        match self {
            Self::X86_64 => (2, 62),
            Self::Arm64 => (2, 183),
            Self::X86 => (1, 3),
            Self::Arm => (1, 40),
            Self::RiscV64 => (2, 243),
        }
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub inspected_apks: Vec<String>,
    pub deferred_apks: Vec<String>,
    pub libraries: BTreeMap<Abi, BTreeSet<String>>,
    pub unsupported_abis: BTreeSet<String>,
    pub has_dex: bool,
    skipped_required: bool,
    native_count: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeRequirement {
    NativeX86_64,
    Translate(translation::TranslationTarget),
    ManagedAndroid,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Plan {
    Candidate(RuntimeRequirement),
    ReviewRequired(RuntimeRequirement),
    Refused(&'static str),
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

// Linux O_PATH | O_NOFOLLOW: pin the inode and inspect its type without
// opening a device or blocking on a FIFO. Reopen the same regular file by fd.
fn open_regular(path: &Path) -> io::Result<std::fs::File> {
    let handle = OpenOptions::new().read(true).custom_flags(0o10000000 | 0o400000).open(path)?;
    let expected = handle.metadata()?;
    if !expected.is_file() {
        return Err(invalid("expected a regular local file"));
    }
    let file = std::fs::File::open(format!("/proc/self/fd/{}", handle.as_raw_fd()))?;
    let actual = file.metadata()?;
    if !actual.is_file() || (actual.dev(), actual.ino()) != (expected.dev(), expected.ino()) {
        return Err(invalid("local file identity changed"));
    }
    Ok(file)
}

fn supported_elf(bytes: &[u8; 64], abi: Abi, shared_library_only: bool) -> bool {
    let (class, machine) = abi.machine();
    let kind = u16::from_le_bytes([bytes[16], bytes[17]]);
    bytes.starts_with(b"\x7fELF")
        && bytes[4] == class
        && bytes[5] == 1
        && bytes[6] == 1
        && (kind == 3 || !shared_library_only && kind == 2)
        && u16::from_le_bytes([bytes[18], bytes[19]]) == machine
        && u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]) == 1
}

// APKs are untrusted and handled solely as archives. Require an Android manifest member,
// but leave actual manifest, app signatures and package/split consistency to an installer.
fn inspect_apk<R: Read + Seek>(
    archive: &mut Archive<R>,
    label: String,
    report: &mut Report,
) -> io::Result<()> {
    if !archive.entries.iter().any(|e| e.name == "AndroidManifest.xml" && !e.directory && e.size != 0) {
        return Err(invalid(format!("{label:?}: missing AndroidManifest.xml")));
    }
    for entry in archive.entries.clone() {
        if !entry.directory
            && entry.name.starts_with("classes")
            && entry.name.ends_with(".dex")
            && !entry.name.contains('/')
        {
            report.has_dex = true;
        }
        if entry.directory || !entry.name.starts_with("lib/") || !entry.name.ends_with(".so") {
            continue;
        }
        let (abi, name) = entry.name["lib/".len()..]
            .split_once('/')
            .filter(|(_, lib)| !lib.contains('/') && lib.len() > ".so".len())
            .ok_or_else(|| invalid(format!("{label:?}: malformed native library path")))?;
        report.native_count += 1;
        if report.native_count > MAX_NATIVE_LIBRARIES {
            return Err(invalid("too many native libraries in inspected APKs"));
        }
        let Some(abi) = Abi::parse(abi) else {
            report.unsupported_abis.insert(abi.to_owned());
            continue;
        };
        if !supported_elf(&archive.prefix::<64>(&entry)?, abi, true) {
            return Err(invalid(format!("{label:?}: ELF header disagrees with library path {}", entry.name)));
        }
        if !report.libraries.entry(abi).or_default().insert(name.to_owned()) {
            return Err(invalid(format!("{label:?}: duplicate {} library {name}", abi.name())));
        }
    }
    report.inspected_apks.push(label);
    Ok(())
}

fn is_apk_name(name: &str) -> bool {
    Path::new(name).extension().and_then(|part| part.to_str())
        .is_some_and(|part| part.eq_ignore_ascii_case("apk"))
}

fn required_split(name: &str) -> bool {
    let filename = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    let stem = filename.strip_suffix(".apk").unwrap_or(&filename);
    filename == "base.apk"
        || filename == "base-master.apk"
        || filename == "universal.apk"
        || stem.split('.').count() >= 3 && !stem.starts_with("split_")
        || ["x86_64", "x86", "arm64_v8a", "arm64-v8a", "armeabi_v7a", "armeabi-v7a", "armeabi", "riscv64"]
            .into_iter()
            .any(|abi| stem == abi || stem.strip_suffix(abi).is_some_and(|s| s.ends_with(['.', '-', '_'])))
}

fn apk_label(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

pub fn inspect(path: &Path) -> io::Result<Report> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "apk" | "apkm" | "apks" | "xapk") {
        return Err(invalid("expected a local .apk, .apkm, .apks or .xapk file"));
    }
    let file = open_regular(path)?;
    let len = file.metadata()?.len();
    let mut archive = Archive::open(file, len, MAX_PACKAGE_READ)?;
    let mut report = Report::default();
    if ext == "apk" {
        inspect_apk(&mut archive, apk_label(path), &mut report)?;
        return Ok(report);
    }

    let mut apks: Vec<Entry> = archive.entries.iter().filter(|e| {
        !e.directory && is_apk_name(&e.name)
    }).cloned().collect();
    if apks.is_empty() || apks.len() > MAX_INNER_APKS {
        return Err(invalid("bundle APK count outside supported bounds"));
    }
    let mut filenames = BTreeSet::new();
    for e in &apks {
        if !filenames.insert(e.name.rsplit('/').next().unwrap_or(&e.name).to_ascii_lowercase()) {
            return Err(invalid("duplicate bundle APK basename"));
        }
    }
    apks.sort_by(|a, b| required_split(&b.name).cmp(&required_split(&a.name)).then(a.name.cmp(&b.name)));
    let mut expanded = 0;
    for entry in apks {
        if entry.size > MAX_INNER_APK
            || entry.compressed > MAX_INNER_APK
            || expanded + entry.size > MAX_NESTED_BYTES
        {
            report.skipped_required |= required_split(&entry.name);
            report.deferred_apks.push(entry.name);
            continue;
        }
        let bytes = archive.bounded_bytes(&entry, MAX_INNER_APK)?;
        expanded += entry.size;
        let mut inner = Archive::open(Cursor::new(bytes), entry.size, MAX_INNER_READ)?;
        inspect_apk(&mut inner, entry.name, &mut report)?;
    }
    if report.inspected_apks.is_empty() {
        return Err(invalid("no APK could be inspected within the bundle budget"));
    }
    Ok(report)
}

/// Reports what an x86_64 Linux Android runtime would need for the observed
/// native libraries. Reporting a requirement does not certify a runtime, dependency
/// closure, APK origin, or app compatibility.
pub fn plan(report: &Report) -> Plan {
    if report.skipped_required {
        return Plan::Refused("a base or recognized ABI split exceeds the inspection budget");
    }
    if !report.unsupported_abis.is_empty() {
        return Plan::Refused("a native library uses an unrecognized ABI");
    }
    if report.libraries.is_empty() {
        return if report.has_dex && report.deferred_apks.is_empty() {
            Plan::Candidate(RuntimeRequirement::ManagedAndroid)
        } else {
            Plan::Refused("no supported native or fully inspected managed code was found")
        };
    }
    let covers_all = |abi: Abi| {
        report.libraries.get(&abi).is_some_and(|set| report.libraries.values().all(|v| v.is_subset(set)))
    };
    let requirement = if covers_all(Abi::X86_64) {
        RuntimeRequirement::NativeX86_64
    } else if covers_all(Abi::Arm64) {
        RuntimeRequirement::Translate(translation::X86_64_TO_ARM64)
    } else {
        return Plan::Refused("no supported ABI covers the observed native library names");
    };
    if report.deferred_apks.is_empty() {
        Plan::Candidate(requirement)
    } else {
        Plan::ReviewRequired(requirement)
    }
}

// Reusable package execution state; independent of the selected managed/native backends.
pub mod runtime_session;

// Read-only application eligibility; authored regressions never admit an unknown package.
pub mod launch;
