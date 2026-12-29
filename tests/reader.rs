//! The program that Java's signature check reads an APK through, over pipes.
use common::{elf, zip};
use std::{fs, io::{Read, Write}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}};

struct Reader { child: Child, input: Option<ChildStdin>, output: ChildStdout, folder: tempfile::TempDir }
impl Reader {
    fn start(apk: &[u8]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("app.apkm"), zip(&[("one.apk", apk)])).unwrap();
        let mut child = Self::command().arg(folder.path().join("app.apkm")).arg("one.apk").spawn().unwrap();
        let mut reader = Self { input: child.stdin.take(), output: child.stdout.take().unwrap(), child, folder };
        assert_eq!((reader.get(8), reader.long()), (b"DDBAPK01".to_vec(), apk.len() as u64));
        reader.get(16);
        reader
    }
    fn command() -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ddb-nested-apk-reader"));
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }
    fn get(&mut self, n: usize) -> Vec<u8> { let mut data = vec![0; n]; self.output.read_exact(&mut data).unwrap(); data }
    fn int(&mut self) -> u32 { u32::from_be_bytes(self.get(4).try_into().unwrap()) }
    fn long(&mut self) -> u64 { u64::from_be_bytes(self.get(8).try_into().unwrap()) }
    fn send(&mut self, parts: &[&[u8]]) { self.input.as_mut().unwrap().write_all(&parts.concat()).unwrap(); }
    fn ask(&mut self, offset: u64, length: u32) { self.send(&[&offset.to_be_bytes(), &length.to_be_bytes()]); }
    /// An asset request with a path.
    fn path(&mut self, request: u8, path: &str) { self.send(&[&[request], &(path.len() as u16).to_be_bytes(), path.as_bytes()]); }
    fn assets(apk: &[u8], count: u32) -> Self {
        let mut reader = Self::start(apk);
        reader.ask(u64::MAX, 0);
        assert_eq!((reader.get(8), reader.int()), (b"DDBAST01".to_vec(), count));
        reader
    }
    /// Close its input and return whether it was content, and what it said.
    fn end(mut self) -> (bool, String) {
        drop(self.input.take());
        let mut said = String::new();
        self.child.stderr.take().unwrap().read_to_string(&mut said).unwrap();
        drop(self.folder);
        (self.child.wait().unwrap().success(), said)
    }
    fn refuses(self, why: &str) { let (good, said) = self.end(); assert!(!good && said.contains(why), "expected {why:?}, but it said {said:?}"); }
}

fn app() -> Vec<u8> {
    zip(&[("AndroidManifest.xml", b"manifest"), ("lib/arm64-v8a/liba.so", &elf(183)), ("lib/arm64-v8a/libb.so", &elf(183)), ("lib/x86_64/liba.so", &elf(62)), ("lib/readme.txt", b""), ("assets/a/b.txt", b"0123456789"), ("assets/c.png", b"picture")])
}

#[test]
fn it_reads_any_part_of_the_apk() {
    let apk = app();
    let mut reader = Reader::start(&apk);
    for (offset, length) in [(0, 4), (100, 50), (apk.len() - 22, 22), (3, 1)] {
        reader.ask(offset as u64, length as u32);
        assert_eq!(reader.get(length), apk[offset..offset + length]);
    }
    let (good, said) = reader.end();
    assert!(good && said.contains("expanded_disk_bytes=0"), "{said}");
    for (offset, length) in [(apk.len() as u64, 1), (0, 0), (0, 1 << 20), (u64::MAX - 5, 100)] {
        let mut reader = Reader::start(&apk);
        reader.ask(offset, length);
        reader.refuses("requested APK range exceeds bounds");
    }
    let mut reader = Reader::start(&apk);
    reader.send(&[b"half"]);
    reader.refuses("");
}

#[test]
fn it_tells_who_the_app_is_once() {
    let mut reader = Reader::start(&app());
    reader.ask(u64::MAX - 2, 0);
    // An app with code is not only assets.
    assert_eq!((reader.get(8), reader.long()), (b"DDBROLE1".to_vec(), 0));
    reader.ask(u64::MAX - 1, 0);
    assert_eq!((reader.get(8), reader.int(), reader.get(8)), (b"DDBID001".to_vec(), 8, b"manifest".to_vec()));
    assert_eq!(reader.get(18), b"\x02\x09arm64-v8a\x06x86_64");
    reader.ask(u64::MAX - 1, 0);
    reader.refuses("unsupported asset broker request");
    let mut reader = Reader::start(&app());
    for _ in 0..2 { reader.ask(u64::MAX - 2, 0); }
    reader.refuses("unsupported asset broker request");

    let bad: [&[(&str, &[u8])]; 6] = [&[("a", b"b")], &[("AndroidManifest.xml", b"")], &[("AndroidManifest.xml", b"m"), ("lib/mips/liba.so", &elf(8))], &[("AndroidManifest.xml", b"m"), ("lib/x86_64/liba.so", &elf(183))],
        &[("AndroidManifest.xml", b"m"), ("lib/liba.so", &elf(183))], &[("AndroidManifest.xml", b"m"), ("lib/armeabi/liba.so", &elf(40))]];
    for files in bad {
        let mut reader = Reader::start(&zip(files));
        reader.ask(u64::MAX - 1, 0);
        reader.refuses("verified APK install metadata");
    }
    let many: Vec<(String, Vec<u8>)> = (0..513).map(|i| (format!("lib/arm64-v8a/lib{i}.so"), elf(183))).chain([("AndroidManifest.xml".into(), b"m".to_vec())]).collect();
    let mut reader = Reader::start(&zip(&many.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>()));
    reader.ask(u64::MAX - 1, 0);
    reader.refuses("verified APK install metadata");
}

#[test]
fn it_knows_an_apk_with_only_assets() {
    // The empty resource table that aapt2 writes.
    let mut table = [0; 40];
    for (at, value) in [(0, 2), (2, 12), (4, 40), (12, 1), (14, 28), (16, 28), (29, 1), (32, 28)] { table[at] = value; }
    let part = |more: &[(&str, &[u8])]| zip(&[&[("AndroidManifest.xml", b"manifest".as_slice()), ("resources.arsc", &table), ("META-INF/MANIFEST.MF", b"list"), ("stamp-cert-sha256", &[0; 32]), ("assets/a.bin", b"data")], more].concat());
    let role = |apk: &[u8]| { let mut reader = Reader::start(apk); reader.ask(u64::MAX - 2, 0); reader.get(8); let size = reader.long(); assert!(reader.end().0); size };
    assert_eq!(role(&part(&[])), 8 + 40 + 4 + 32 + 4);
    let no_assets = zip(&[("AndroidManifest.xml", b"manifest")]);
    let other_table = zip(&[("AndroidManifest.xml", b"manifest"), ("resources.arsc", &[1; 40]), ("assets/a", b"a")]);
    let long_stamp = zip(&[("AndroidManifest.xml", b"manifest"), ("stamp-cert-sha256", &[0; 33]), ("assets/a", b"a")]);
    for apk in [part(&[("classes.dex", b"dex")]), part(&[("assets/hidden.DEX", b"dex")]), no_assets, other_table, long_stamp] { assert_eq!(role(&apk), 0); }
    let many: Vec<String> = (0..10_001).map(|i| format!("assets/{i}")).collect();
    assert_eq!(role(&zip(&many.iter().map(|n| (n.as_str(), b"".as_slice())).collect::<Vec<_>>())), 0);
}

#[test]
fn it_serves_assets_and_nothing_else() {
    let mut reader = Reader::assets(&app(), 2);
    reader.path(4, "");
    assert_eq!((reader.int(), reader.get(3), reader.get(7)), (2, b"\0\x01a".to_vec(), b"\0\x05c.png".to_vec()));
    reader.path(5, "a/b.txt");
    assert_eq!(reader.long(), 10);
    reader.long();
    reader.path(1, "a/b.txt");
    assert_eq!((reader.int(), reader.long()), (1, 10));
    reader.path(1, "c.png");
    assert_eq!((reader.int(), reader.long()), (2, 7));
    let read = |reader: &mut Reader, file: u32, offset: u64, length: u32| {
        reader.send(&[&[2], &file.to_be_bytes(), &offset.to_be_bytes(), &length.to_be_bytes()]);
        let n = reader.int();
        reader.get(n as usize)
    };
    assert_eq!(read(&mut reader, 1, 7, 100), b"789");
    assert_eq!(read(&mut reader, 2, 0, 3), b"pic");
    assert_eq!(read(&mut reader, 1, 10, 1), b"");
    for (file, inner) in [(0u32, 0), (1, 10), (2, 0)] { reader.send(&[&[6], &file.to_be_bytes()]); assert!(reader.long() > 0); assert_eq!(reader.long(), inner); }
    for (request, bytes) in [(1, 4), (4, 4), (5, 8)] { reader.path(request, "missing"); assert_eq!(reader.get(bytes), vec![if request == 1 { 0 } else { 255 }; bytes]); }
    reader.send(&[&[3, 0, 0, 0, 1]]);
    assert_eq!(reader.get(1), [1]);
    assert!(reader.end().0);
    let broken: [&[u8]; 9] = [&[9], &[3, 0, 0, 0, 1], &[6, 0, 0, 0, 5], &[1, 255, 255], &[1, 0, 1, 255], &[2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], &[2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0], &[1, 0], &[3, 0]];
    for request in broken { let mut reader = Reader::assets(&app(), 2); reader.send(&[request]); reader.refuses("refused"); }
    for request in [1, 4, 5] { let mut reader = Reader::assets(&app(), 2); reader.path(request, "../x"); reader.refuses("verified APK asset"); }
    let mut reader = Reader::assets(&app(), 2);
    for _ in 0..5 { reader.path(1, "c.png"); }
    reader.refuses("unsupported asset broker request");
    let mut reader = Reader::assets(&app(), 2);
    reader.path(1, "c.png");
    reader.send(&[&[2, 0, 0, 0, 1], &99u64.to_be_bytes(), &1u32.to_be_bytes()]);
    reader.refuses("verified APK asset index or read");
}

#[test]
fn it_names_what_is_wrong_with_the_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("app.apkm");
    let run = |args: &[&std::ffi::OsStr]| { let done = Reader::command().stdin(Stdio::null()).args(args).output().unwrap(); assert!(!done.status.success()); String::from_utf8(done.stderr).unwrap() };
    assert!(run(&[path.as_os_str()]).contains("expected bundle and exact member"));
    assert!(run(&[path.as_os_str(), std::os::unix::ffi::OsStrExt::from_bytes(b"\xff.apk")]).contains("invalid member name"));
    let good = zip(&[("one.apk", &app().repeat(20))]);
    // Damage the compressed data itself, at its start and its middle.
    let reasons: Vec<String> = [37 + 6, good.len() / 2].iter().map(|at| { let mut bad = good.clone(); bad[*at] ^= 0x5a; fs::write(&path, bad).unwrap(); run(&[path.as_os_str(), "one.apk".as_ref()]) }).collect();
    for reason in reasons { assert!(reason.contains("nested APK validation or index construction: "), "{reason}"); }
}
