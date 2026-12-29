use std::{
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    process::Command,
};

use droidbridge::{
    inspect, plan,
    Abi, Plan, RuntimeRequirement,
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

struct TempDir(tempfile::TempDir);

impl TempDir {
    fn new() -> Self { Self(tempfile::tempdir().unwrap()) }

    fn save(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, bytes).unwrap();
        path
    }
}

fn elf(class: u8, machine: u16) -> [u8; 64] {
    let mut bytes = [0; 64];
    bytes[..7].copy_from_slice(&[0x7f, b'E', b'L', b'F', class, 1, 1]);
    bytes[16..18].copy_from_slice(&3u16.to_le_bytes());
    bytes[18..20].copy_from_slice(&machine.to_le_bytes());
    bytes[20] = 1;
    bytes
}

fn archive(files: &[(&str, &[u8])], compression: CompressionMethod) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(compression);
    for (name, bytes) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn apk(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut entries = vec![("AndroidManifest.xml", b"synthetic-manifest-member".as_slice())];
    entries.extend_from_slice(files);
    archive(&entries, CompressionMethod::Stored)
}

fn app(args: &[&Path]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_droidbridge")).args(args).output().unwrap()
}

fn require_error(path: &Path, part: &str) {
    let err = inspect(path).unwrap_err().to_string();
    assert!(err.contains(part), "expected {part:?}, got {err:?}");
}

fn central_entries(bytes: &[u8]) -> Vec<usize> {
    let end = bytes.len() - 22;
    assert_eq!(&bytes[end..end + 4], b"PK\x05\x06");
    let mut at = u32::from_le_bytes(bytes[end + 16..end + 20].try_into().unwrap()) as usize;
    let mut result = Vec::new();
    while at < end {
        assert_eq!(&bytes[at..at + 4], b"PK\x01\x02");
        result.push(at);
        let lengths: usize = [28, 30, 32].into_iter().map(|i|
            u16::from_le_bytes(bytes[at + i..at + i + 2].try_into().unwrap()) as usize
        ).sum();
        at += 46 + lengths;
    }
    assert_eq!(at, end);
    result
}

fn replace_bytes(mut bytes: Vec<u8>, from: &[u8], to: &[u8]) -> Vec<u8> {
    assert_eq!(from.len(), to.len());
    let locations: Vec<_> = bytes.windows(from.len()).enumerate()
        .filter_map(|(i, window)| (window == from).then_some(i)).collect();
    assert_eq!(locations.len(), 2, "only local and central filename should match");
    for i in locations {
        bytes[i..i + from.len()].copy_from_slice(to);
    }
    bytes
}

#[test]
fn xapk_arm64_reports_translation_requirement_without_a_launcher() {
    let dir = TempDir::new();
    let base = apk(&[("classes.dex", b"synthetic-dex-entry")]);
    let abi = apk(&[("lib/arm64-v8a/libfixture.so", &elf(2, 183))]);
    let path = dir.save("fixture.xapk", &archive(&[
        ("com.example.fixture.apk", &base),
        ("config.arm64_v8a.apk", &abi),
        ("manifest.json", b"{}"),
    ], CompressionMethod::Deflated));
    let report = inspect(&path).unwrap();
    assert_eq!(report.inspected_apks, ["com.example.fixture.apk", "config.arm64_v8a.apk"]);
    assert!(report.deferred_apks.is_empty());
    assert!(report.has_dex);
    assert_eq!(report.libraries[&Abi::Arm64].iter().collect::<Vec<_>>(), ["libfixture.so"]);
    assert_eq!(plan(&report), Plan::Candidate(RuntimeRequirement::TranslatedArm64));
    let output = app(&[Path::new("plan"), &path]);
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout).unwrap().contains("Required: arm64-v8a to x86_64 CPU translation"));
}

#[test]
fn native_plan_only_when_one_abi_covers_observed_libraries() {
    let dir = TempDir::new();
    let full = dir.save("full.apk", &apk(&[
        ("lib/x86_64/liba.so", &elf(2, 62)),
        ("lib/arm64-v8a/liba.so", &elf(2, 183)),
    ]));
    assert_eq!(plan(&inspect(&full).unwrap()), Plan::Candidate(RuntimeRequirement::NativeX86_64));
    let output = app(&[Path::new("plan"), &full]);
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout).unwrap()
        .contains("This says nothing about which Android services the app needs."));

    let partial = dir.save("partial.apk", &apk(&[
        ("lib/x86_64/liba.so", &elf(2, 62)),
        ("lib/arm64-v8a/liba.so", &elf(2, 183)),
        ("lib/arm64-v8a/libb.so", &elf(2, 183)),
    ]));
    assert_eq!(plan(&inspect(&partial).unwrap()), Plan::Candidate(RuntimeRequirement::TranslatedArm64));

    let incompatible = dir.save("incompatible.apk", &apk(&[
        ("lib/x86_64/liba.so", &elf(2, 62)),
        ("lib/arm64-v8a/libb.so", &elf(2, 183)),
    ]));
    assert!(matches!(plan(&inspect(&incompatible).unwrap()), Plan::Refused(_)));
}

#[test]
fn managed_only_needs_a_dex_member_and_unknown_abis_fail_closed() {
    let dir = TempDir::new();
    let managed = dir.save("managed.apk", &apk(&[("classes.dex", b"fixture")]));
    assert_eq!(plan(&inspect(&managed).unwrap()), Plan::Candidate(RuntimeRequirement::ManagedAndroid));
    let empty = dir.save("empty.apk", &apk(&[]));
    assert!(matches!(plan(&inspect(&empty).unwrap()), Plan::Refused(_)));
    let unknown = dir.save("unknown.apk", &apk(&[
        ("classes.dex", b"fixture"),
        ("lib/unknown/libfixture.so", &elf(2, 183)),
        ("lib/x86_64/libfixture.so", &elf(2, 62)),
    ]));
    let report = inspect(&unknown).unwrap();
    assert!(report.unsupported_abis.contains("unknown"));
    assert!(matches!(plan(&report), Plan::Refused(_)));
}

#[test]
fn corrupt_or_contradictory_native_prefixes_are_rejected() {
    let dir = TempDir::new();
    let wrong_arch = dir.save("wrong.apk", &apk(&[("lib/arm64-v8a/libbad.so", &elf(2, 62))]));
    require_error(&wrong_arch, "ELF header disagrees");
    let truncated = dir.save("short.apk", &apk(&[("lib/x86_64/libbad.so", b"bad")]));
    require_error(&truncated, "shorter");
    let weird = dir.save("weird.apk", &apk(&[("lib/x86_64/nested/libbad.so", &elf(2, 62))]));
    require_error(&weird, "malformed native library path");
}

#[test]
fn bundle_duplicate_basename_and_duplicate_library_are_rejected() {
    let dir = TempDir::new();
    let a = apk(&[("lib/arm64-v8a/libfixture.so", &elf(2, 183))]);
    let dup = dir.save("dup.apkm", &archive(&[
        ("feature-one/base.apk", &a),
        ("feature-two/base.apk", &a),
    ], CompressionMethod::Stored));
    require_error(&dup, "duplicate bundle APK basename");
    let dup = dir.save("duplib.apks", &archive(&[
        ("splits/base.apk", &a),
        ("splits/feature.apk", &a),
    ], CompressionMethod::Stored));
    require_error(&dup, "duplicate arm64-v8a library");
}

#[test]
fn paths_and_non_regular_inputs_are_rejected() {
    let dir = TempDir::new();
    let zip = apk(&[("abc/escape", b"ignored"), ("abc/normal", b"ignored")]);
    for unsafe_name in [b"../xx/test", b"abc\\escape", b"/xx/escape", b"abc//scape"] {
        let bad = dir.save("unsafe.apk", &replace_bytes(zip.clone(), b"abc/escape", unsafe_name));
        require_error(&bad, "unsafe ZIP entry path");
    }
    let dup = dir.save("duplicate.apk", &replace_bytes(zip, b"abc/escape", b"abc/normal"));
    require_error(&dup, "duplicate ZIP entry");

    let target = dir.save("regular.apk", &apk(&[]));
    let symlink = dir.0.path().join("link.apk");
    std::os::unix::fs::symlink(&target, &symlink).unwrap();
    assert!(inspect(&symlink).is_err());

    let child = dir.0.path().join("directory.apk");
    fs::create_dir(&child).unwrap();
    require_error(&child, "regular local file");

    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file("AndroidManifest.xml", SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)).unwrap();
    writer.write_all(b"fixture").unwrap();
    writer.add_symlink("assets/link", "../../external", SimpleFileOptions::default()).unwrap();
    let entry_link = dir.save("entrylink.apk", &writer.finish().unwrap().into_inner());
    require_error(&entry_link, "symlink ZIP entry");
}

#[test]
fn declared_oversized_optional_split_remains_tentative_and_required_split_blocks() {
    let dir = TempDir::new();
    let base = apk(&[("lib/x86_64/libfixture.so", &elf(2, 62))]);
    for (name, expected) in [
        ("UnityDataAssetPack.apk", Plan::ReviewRequired(RuntimeRequirement::NativeX86_64)),
        ("base-master.apk", Plan::Refused("a base or recognized ABI split exceeds the inspection budget")),
        ("split_config.arm64_v8a.apk", Plan::Refused("a base or recognized ABI split exceeds the inspection budget")),
    ] {
        let mut zip = archive(&[("base.apk", &base), (name, b"not opened")], CompressionMethod::Deflated);
        let central = central_entries(&zip)[1];
        let local = u32::from_le_bytes(zip[central + 42..central + 46].try_into().unwrap()) as usize;
        let size = (65u32 * 1024 * 1024).to_le_bytes();
        zip[central + 24..central + 28].copy_from_slice(&size);
        zip[local + 22..local + 26].copy_from_slice(&size);
        let path = dir.save("deferred.apkm", &zip);
        let report = inspect(&path).unwrap();
        assert_eq!(report.deferred_apks, [name]);
        assert_eq!(plan(&report), expected);
        if matches!(expected, Plan::ReviewRequired(_)) {
            let output = app(&[Path::new("plan"), &path]);
            assert_eq!(output.status.code(), Some(2));
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert!(stdout.contains("Tentative requirement: native x86_64"));
            assert!(stdout.contains("Retain all original splits."));
        }
    }
}

#[test]
fn invalid_zip_metadata_is_rejected_before_entry_reads() {
    let dir = TempDir::new();
    let original = apk(&[("classes.dex", b"dex")]);
    let end = original.len() - 22;
    let mut count = original.clone();
    count[end + 10..end + 12].copy_from_slice(&u16::MAX.to_le_bytes());
    let bad = dir.save("count.apk", &count);
    require_error(&bad, "directory size, count or position");

    let mut disk = original.clone();
    disk[end + 4] = 1;
    let bad = dir.save("disk.apk", &disk);
    require_error(&bad, "multi-volume");

    let mut unsupported = original.clone();
    let entry = central_entries(&unsupported)[0];
    unsupported[entry + 10..entry + 12].copy_from_slice(&99u16.to_le_bytes());
    let bad = dir.save("compression.apk", &unsupported);
    require_error(&bad, "unsupported ZIP compression method");

    let mut enc = original.clone();
    let entry = central_entries(&enc)[0];
    enc[entry + 8] |= 1;
    let bad = dir.save("encrypted.apk", &enc);
    require_error(&bad, "encrypted");
}

#[test]
fn malformed_nested_zip_and_missing_manifest_are_not_treated_as_valid() {
    let dir = TempDir::new();
    let malformed = dir.save("malformed.xapk", &archive(&[("base.apk", b"not zip")], CompressionMethod::Deflated));
    assert!(inspect(&malformed).is_err());
    let missing = dir.save("missing.apk", &archive(&[("classes.dex", b"fixture")], CompressionMethod::Stored));
    require_error(&missing, "missing AndroidManifest.xml");
    let wrong_type = dir.save("invalid.zip", &apk(&[]));
    require_error(&wrong_type, "expected a local");
}

#[test]
fn only_the_unique_terminal_eocd_is_accepted() {
    let dir = TempDir::new();
    let mut zip = apk(&[]);
    let old_end = zip.len() - 22;
    zip[old_end + 20] = 22;
    zip.extend_from_slice(b"PK\x05\x06");
    zip.extend_from_slice(&[0; 18]);
    let file = dir.save("ambiguous.apk", &zip);
    require_error(&file, "ambiguous");
}

#[test]
fn local_header_conflicts_and_file_parents_are_refused() {
    let dir = TempDir::new();
    let standalone = apk(&[("classes.dex", b"dex")]);
    let mut wrong_name = standalone.clone();
    wrong_name[30] = b'Z';
    require_error(&dir.save("name.apk", &wrong_name), "local ZIP name");
    let mut wrong_flags = standalone.clone();
    wrong_flags[6] ^= 8;
    require_error(&dir.save("flags.apk", &wrong_flags), "local ZIP header");
    let mut wrong_crc = standalone;
    wrong_crc[14] ^= 1;
    require_error(&dir.save("crc.apk", &wrong_crc), "local ZIP CRC");
    let file_parent = dir.save("parent.apk", &apk(&[("assets", b"file"), ("assets/item", b"nested")]));
    require_error(&file_parent, "file as its parent");
}

#[test]
fn zip_allows_an_apk_metadata_gap_before_the_central_directory() {
    let dir = TempDir::new();
    let mut zip = apk(&[("classes.dex", b"fixture")]);
    let central = central_entries(&zip)[0];
    let opaque_gap = b"opaque fixture; not a real signature";
    zip.splice(central..central, opaque_gap.iter().copied());
    let eocd_offset_field = zip.len() - 6;
    zip[eocd_offset_field..eocd_offset_field + 4]
        .copy_from_slice(&((central + opaque_gap.len()) as u32).to_le_bytes());
    assert_eq!(plan(&inspect(&dir.save("gapped.apk", &zip)).unwrap()), Plan::Candidate(RuntimeRequirement::ManagedAndroid));
}

#[test]
fn nested_full_deflate_is_crc_checked_and_must_end_at_declared_boundary() {
    let dir = TempDir::new();
    let inner = apk(&[("classes.dex", b"dex")]);
    let original = archive(&[("base.apk", &inner)], CompressionMethod::Deflated);
    let central = central_entries(&original)[0];

    let mut wrong_crc = original.clone();
    wrong_crc[14] ^= 1;
    wrong_crc[central + 16] ^= 1;
    require_error(&dir.save("bad-crc.xapk", &wrong_crc), "CRC disagrees");

    let mut trailing = original.clone();
    trailing.insert(central, 0);
    let new_central = central + 1;
    let eocd_offset_field = trailing.len() - 6;
    trailing[eocd_offset_field..eocd_offset_field + 4].copy_from_slice(&(new_central as u32).to_le_bytes());
    let compressed = le_u32(&trailing[18..22]) + 1;
    trailing[18..22].copy_from_slice(&compressed.to_le_bytes());
    trailing[new_central + 20..new_central + 24].copy_from_slice(&compressed.to_le_bytes());
    require_error(&dir.save("trailing.xapk", &trailing), "trailing compressed");

    let mut truncated = original;
    let eocd_offset_field = truncated.len() - 6;
    truncated[eocd_offset_field..eocd_offset_field + 4].copy_from_slice(&((central - 1) as u32).to_le_bytes());
    truncated.remove(central - 1);
    let compressed = le_u32(&truncated[18..22]) - 1;
    truncated[18..22].copy_from_slice(&compressed.to_le_bytes());
    truncated[central - 1 + 20..central - 1 + 24].copy_from_slice(&compressed.to_le_bytes());
    let err = inspect(&dir.save("truncated.xapk", &truncated)).unwrap_err().to_string();
    assert!(err.contains("deflate"), "{err}");
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes.try_into().unwrap())
}

#[test]
fn classic_data_descriptors_are_checked_before_looking_at_members() {
    let dir = TempDir::new();
    let original = apk(&[("classes.dex", b"dex")]);
    let central_start = central_entries(&original)[0];
    for signed in [false, true] {
        let mut zip = original.clone();
        let mut descriptor = if signed { b"PK\x07\x08".to_vec() } else { Vec::new() };
        descriptor.extend_from_slice(&zip[14..26]);
        let second = 30 + "AndroidManifest.xml".len() + b"synthetic-manifest-member".len();
        assert_eq!(&zip[second..second + 4], b"PK\x03\x04");
        zip[6] |= 8;
        zip[14..26].fill(0);
        zip.splice(second..second, descriptor.iter().copied());
        let central = central_start + descriptor.len();
        zip[central + 8] |= 8;
        let second_central = central + 46 + "AndroidManifest.xml".len();
        assert_eq!(&zip[second_central..second_central + 4], b"PK\x01\x02");
        zip[second_central + 42..second_central + 46].copy_from_slice(&((second + descriptor.len()) as u32).to_le_bytes());
        let end = zip.len() - 6;
        zip[end..end + 4].copy_from_slice(&(central as u32).to_le_bytes());

        let path = dir.save("descriptor.apk", &zip);
        assert_eq!(plan(&inspect(&path).unwrap()), Plan::Candidate(RuntimeRequirement::ManagedAndroid));
        zip[second + if signed { 4 } else { 0 }] ^= 1;
        require_error(&dir.save("bad-descriptor.apk", &zip), "invalid or ambiguous ZIP data descriptor");
    }
}

#[test]
fn refuses_a_fifo_without_blocking_or_reading_it() {
    let dir = TempDir::new();
    let fifo = dir.0.path().join("pipe.apk");
    assert!(Command::new("mkfifo").arg(&fifo).status().unwrap().success());
    require_error(&fifo, "regular local file");
}

#[test]
fn nested_apk_extensions_are_ascii_case_insensitive() {
    let dir = TempDir::new();
    let base = apk(&[("classes.dex", b"dex")]);
    let native = apk(&[("lib/arm64-v8a/libx.so", &elf(2, 183))]);
    let bundle = archive(&[("base.apk", &base), ("feature.APK", &native)], CompressionMethod::Stored);
    let report = inspect(&dir.save("fixture.XAPK", &bundle)).unwrap();
    assert!(report.libraries.contains_key(&Abi::Arm64));
    assert!(matches!(plan(&report), Plan::Candidate(RuntimeRequirement::TranslatedArm64)));
    let dup = archive(&[("base.apk", &base), ("sub/BASE.APK", &native)], CompressionMethod::Stored);
    require_error(&dir.save("duplicate.XAPK", &dup), "duplicate bundle APK basename");
}

#[test]
fn zip_path_override_and_unsupported_format_extra_fields_are_refused() {
    let dir = TempDir::new();
    let original = apk(&[]);
    let central = central_entries(&original)[0];
    let name_len = u16::from_le_bytes(original[central + 28..central + 30].try_into().unwrap()) as usize;
    for field in [0x0001u16, 0x7075, 0x9901] {
        let mut zip = original.clone();
        let extra = [field as u8, (field >> 8) as u8, 0, 0];
        zip.splice(central + 46 + name_len..central + 46 + name_len, extra);
        zip[central + 30..central + 32].copy_from_slice(&4u16.to_le_bytes());
        let central_size_at = zip.len() - 10;
        let new_size = (46 + name_len + 4) as u32;
        zip[central_size_at..central_size_at + 4].copy_from_slice(&new_size.to_le_bytes());
        require_error(&dir.save("extra.apk", &zip), "ZIP64, alternate Unicode path, or AES extra field");
    }
}

#[test]
fn every_processor_has_its_name_and_its_elf_kind() {
    let dir = TempDir::new();
    let kinds = [("x86_64", 2, 62), ("arm64-v8a", 2, 183), ("x86", 1, 3), ("armeabi-v7a", 1, 40), ("riscv64", 2, 243)];
    let files: Vec<_> = kinds.iter().map(|(name, class, machine)| (format!("lib/{name}/liba.so"), elf(*class, *machine))).collect();
    let path = dir.save("all.apk", &apk(&files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>()));
    let output = app(&[Path::new("inspect"), &path]);
    let stdout = String::from_utf8(output.stdout).unwrap();
    for (name, ..) in kinds { assert!(stdout.contains(&format!("Observed native library: {name} \"liba.so\"")), "{stdout}"); }
    assert!(output.status.success() && !stdout.contains("Target host"));
}

#[test]
fn what_cannot_be_planned_is_said() {
    let dir = TempDir::new();
    let managed = dir.save("managed.apk", &apk(&[("classes.dex", b"dex")]));
    let unknown = dir.save("unknown.apk", &apk(&[("lib/mips/liba.so", &elf(1, 8))]));
    let plan = |path: &Path| { let output = app(&[Path::new("plan"), path]); (output.status.code(), String::from_utf8(output.stdout).unwrap()) };
    let (code, said) = plan(&managed);
    assert!(code == Some(0) && said.contains("Android managed runtime"));
    let (code, said) = plan(&unknown);
    assert!(code == Some(2) && said.contains("Unrecognized native ABI: \"mips\"") && said.contains("Refused: "));
}

#[test]
fn too_much_is_refused() {
    let dir = TempDir::new();
    let library = elf(2, 183);
    let names: Vec<_> = (0..257).map(|i| format!("lib/arm64-v8a/lib{i}.so")).collect();
    require_error(&dir.save("many.apk", &apk(&names.iter().map(|n| (n.as_str(), library.as_slice())).collect::<Vec<_>>())), "too many native libraries");
    require_error(&dir.save("none.apks", &archive(&[("a.txt", b"")], CompressionMethod::Stored)), "bundle APK count");
    let names: Vec<_> = (0..49).map(|i| format!("{i}.apk")).collect();
    require_error(&dir.save("many.apks", &archive(&names.iter().map(|n| (n.as_str(), b"".as_slice())).collect::<Vec<_>>(), CompressionMethod::Stored)), "bundle APK count");
    let mut large = archive(&[("a.apk", b"x")], CompressionMethod::Deflated);
    let central = central_entries(&large)[0];
    for at in [22, central + 24] { large[at..at + 4].copy_from_slice(&(65u32 << 20).to_le_bytes()); }
    require_error(&dir.save("large.apks", &large), "no APK could be inspected");
}

#[test]
fn archives_that_hide_something_are_refused() {
    let dir = TempDir::new();
    let good = apk(&[("classes.dex", b"dex")]);
    let end = good.len() - 22;
    // Something before the archive, with every position corrected.
    let after = |start: &[u8]| {
        let mut file = [start, &good].concat();
        for at in central_entries(&good).into_iter().map(|c| c + 42).chain([end + 16]) {
            let value = u32::from_le_bytes(good[at..at + 4].try_into().unwrap()) + start.len() as u32;
            file[at + start.len()..at + start.len() + 4].copy_from_slice(&value.to_le_bytes());
        }
        file
    };
    require_error(&dir.save("before.apk", &after(b"MZxx")), "prefixed ZIP");
    // Android's build tools put an entry without a name there. Only that is fine.
    let mut filler = [0; 40];
    filler[..4].copy_from_slice(b"PK\x03\x04");
    filler[28] = 10;
    inspect(&dir.save("filler.apk", &after(&filler))).unwrap();
    for (at, value) in [(0, b'M'), (18, 1), (22, 1), (26, 1), (28, 9)] {
        let mut bad = filler;
        bad[at] = value;
        require_error(&dir.save("before.apk", &after(&bad)), "prefixed ZIP");
    }
    // Two entries at one place.
    let mut twice = archive(&[("a", b"1"), ("b", b"1")], CompressionMethod::Stored);
    let second = central_entries(&twice)[1];
    let local = u32::from_le_bytes(twice[second + 42..second + 46].try_into().unwrap()) as usize;
    twice[local - 1] = b'P';
    twice[second + 42..second + 46].copy_from_slice(&0u32.to_le_bytes());
    require_error(&dir.save("twice.apk", &twice), "disagrees");
}
