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
