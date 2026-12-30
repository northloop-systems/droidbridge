//! Runs the real `droidbridge` with a stand-in for each program around it.
use common::{class, dex, elf, zip, Apk, NATIVE};
use std::{fs, io::Read, os::unix::fs::{symlink, PermissionsExt}, path::{Path, PathBuf}, process::{Command, Output, Stdio}, thread::sleep, time::{Duration, Instant}};
use zip::ZipArchive;

struct Place(tempfile::TempDir);
impl Place {
    fn new() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        let program = Path::new(env!("CARGO_BIN_EXE_droidbridge"));
        let stand_in = env!("CARGO_BIN_EXE_stand-in");
        for folder in ["rt/bin", "rt/jre/bin", "rt/runtime", "rt/java/broker", "rt/aapt", "rt/ndk", "rt/bionic/bin", "rt/bionic/lib64/bionic", "tmp", "tools"] { fs::create_dir_all(place.at(folder)).unwrap(); }
        fs::copy(program, place.at("rt/bin/droidbridge")).unwrap();
        for name in ["rt/bin/viewer", "rt/jre/bin/java", "rt/jre/bin/keytool", "rt/runtime/supervisor", "rt/aapt/aapt2"] { fs::copy(stand_in, place.at(name)).unwrap(); }
        for name in ["rt/java/compat.jar", "rt/java/dex2jvm.jar", "rt/java/apksig.jar", "rt/runtime/libddb_live_jni.so", "rt/runtime/bionic_jni_harness", "rt/runtime/libddb_calls.so", "rt/runtime/calls_guest", "rt/ndk/liblog.so", "rt/ndk/libEGL.so", "rt/ndk/libGLESv2.so", "rt/ndk/libandroid.so", "rt/ndk/libOpenSLES.so", "rt/ndk/libaaudio.so"] { fs::write(place.at(name), name).unwrap(); }
        place
    }
    fn at(&self, name: &str) -> PathBuf { self.0.path().join(name) }
    fn text(&self, name: &str) -> String { fs::read_to_string(self.at(name)).unwrap() }
    fn save(&self, name: &str, data: impl AsRef<[u8]>) { fs::write(self.at(name), data).unwrap(); }
    fn script(&self, name: &str, text: &str) { self.save(name, format!("#!/bin/sh\n{text}\n")); fs::set_permissions(self.at(name), fs::Permissions::from_mode(0o755)).unwrap(); }
    /// Everything happens in this folder, also the user's settings.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(self.at("rt/bin/droidbridge"));
        command.args(args).current_dir(self.0.path()).env("HOME", self.at("home")).env("TMPDIR", self.at("tmp")).env("DDB_HIDDEN", "1").env("ALREADY_OPEN", already_open().to_string()).stdin(Stdio::null());
        for name in ["XDG_DATA_HOME", "XDG_CONFIG_HOME", "XAUTHORITY", "STAND_IN", "STAND_IN_WINDOW"] { command.env_remove(name); }
        command
    }
    fn run(&self, args: &[&str]) -> Output { self.command(args).output().unwrap() }
    fn good(&self, args: &[&str]) -> String {
        let done = self.run(args);
        assert!(done.status.success(), "{args:?}: {}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8(done.stdout).unwrap()
    }
    fn bad(&self, args: &[&str], complaint: &str) {
        let done = self.run(args);
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.code() == Some(1) && said.contains(complaint), "{args:?}: expected {complaint:?}, but it said {said:?}");
    }
    fn bundle(&self, name: &str, parts: &[(&str, &Apk)]) {
        let parts: Vec<_> = parts.iter().map(|(n, a)| (*n, a.bytes())).collect();
        self.save(name, zip(&parts.iter().map(|(n, d)| (*n, d.as_slice())).collect::<Vec<_>>()));
    }
    /// A prepared app in `app`, from the bundle in `good.apkm`.
    fn prepared() -> Self {
        let place = Self::new();
        place.bundle("good.apkm", &[("base.apk", &Apk::base()), ("split_config.arm64_v8a.apk", &Apk::native())]);
        place.good(&["unpack", "good.apkm", "apks"]);
        place.good(&["prepare", "apks", "app"]);
        place
    }
    fn left_over(&self) -> usize { fs::read_dir(self.at("tmp")).unwrap().count() }
}

/// Files that this got from its own caller and passes on, besides those that the
/// four channels replace.
fn already_open() -> usize {
    fs::read_dir("/proc/self/fdinfo").unwrap().flatten().filter(|file| {
        let closes = |text: String| text.lines().find_map(|l| l.strip_prefix("flags:")).is_some_and(|f| u32::from_str_radix(f.trim(), 8).unwrap() & 0o2000000 != 0);
        file.file_name().to_str().unwrap().parse::<u32>().unwrap() >= 7 && fs::read_to_string(file.path()).is_ok_and(|text| !closes(text))
    }).count()
}

fn alive(id: &str) -> bool { fs::read_to_string(format!("/proc/{id}/stat")).is_ok_and(|s| !s.rsplit(") ").next().unwrap().starts_with('Z')) }

#[test]
fn an_app_is_unpacked_and_prepared() {
    let place = Place::prepared();
    let app = format!("package=org.example.app\nversion_code=7\nversion=1.2\nsigner={}\nsplit=split_config.arm64_v8a.apk\n", "a".repeat(64));
    assert_eq!(place.text("apks/app"), app);
    assert_eq!(place.text("app/app"), app + "entry=libmain.so\n");
    assert_eq!(place.text("app/boot/native-declarations.txt"), "com/unity3d/player/NativeLoader\tload\t(Ljava/lang/String;)Z\tS\ncom/unity3d/player/UnityPlayer\tnativeRender\t()Z\tI\n");
    assert_eq!(place.text("app/boot/resources.dump"), "resources\n");
    assert_eq!(place.text("app/boot/native-methods.txt").lines().count(), 3);
    assert_eq!(place.text("app/boot/libddb_calls.so"), "rt/runtime/libddb_calls.so");
    assert_eq!(place.text("app/guest/app"), "org.example.app\nsplit_config.arm64_v8a.apk\n");
    assert_eq!(place.text("app/guest/libddb_admitted_module.so"), "libmain.so");
    for name in ["libgame.so", "liblog.so", "libEGL.so", "libGLESv2.so", "libandroid.so", "libOpenSLES.so", "libaaudio.so", "bionic_jni_harness", "calls_guest", "base.apk", "split_config.arm64_v8a.apk"] { assert!(place.at("app/guest").join(name).exists(), "{name}"); }
    let mut jar = ZipArchive::new(fs::File::open(place.at("app/boot/guest.jar")).unwrap()).unwrap();
    let mut linked = Vec::new();
    jar.by_name("org/example/Plain.class").unwrap().read_to_end(&mut linked).unwrap();
    assert!(linked.windows(22).any(|w| w == b"ddb/runtime/NativeLoad") && linked != class("java/lang/System"));
    assert!(jar.index_for_name("notes.txt").is_some() && jar.index_for_name("folder/").is_none());
    let bundle = ZipArchive::new(fs::File::open(place.at("app/selected.apkm")).unwrap()).unwrap();
    assert_eq!(bundle.file_names().collect::<Vec<_>>(), ["member-0.apk", "member-1.apk"]);
    assert_eq!(fs::metadata(place.at("app/selected.apkm")).unwrap().permissions().mode() & 0o777, 0o400);
    place.bad(&["prepare", "apks", "app"], "exists already");
}

#[test]
fn a_folder_and_a_single_apk_are_apps_too() {
    let place = Place::new();
    fs::create_dir(place.at("folder")).unwrap();
    let screen = |d: &str| Apk::part(Some(&format!("config.{d}")));
    let base = Apk::base().saying("  A: package", "  A: http://schemas.android.com/apk/res/android:requiredSplitTypes(0x0101064e)=\"base__density\"\n  A: package");
    for (name, apk) in [("base.apk", &base), ("split_config.arm64_v8a.apk", &Apk::native()), ("split_config.xhdpi.apk", &screen("xhdpi")), ("split_config.ldpi.apk", &screen("ldpi")), ("split_config.de.apk", &screen("de"))] { place.save(&format!("folder/{name}"), apk.bytes()); }
    // It insists on a screen density, so the best one stays.
    assert!(place.good(&["unpack", "folder", "one"]).ends_with("split=split_config.arm64_v8a.apk\nsplit=split_config.xhdpi.apk\n"));
    place.save("folder/base.apk", Apk::base().bytes());
    assert!(!place.good(&["unpack", "folder", "two"]).contains("dpi") && !place.at("two/split_config.xhdpi.apk").exists());
    let whole = Apk { files: Apk::base().files.into_iter().chain(Apk::native().files).collect() };
    let whole = Apk { files: whole.files.into_iter().chain(Apk::part(None).files).collect() };
    place.save("whole.apk", whole.bytes());
    assert!(!place.good(&["unpack", "whole.apk", "three"]).contains("split="));
    place.good(&["prepare", "three", "app"]);
}

#[test]
fn bad_packages_are_refused() {
    let place = Place::new();
    let (base, native) = (Apk::base(), Apk::native());
    let (arm, other) = ("split_config.arm64_v8a.apk", "split_config.x86_64.apk");
    let signer = |apk: &Apk, text: &str| apk.clone().with("signer", text.into());
    let cases: Vec<(&str, Vec<(&str, Apk)>)> = vec![
        ("no complete Android app", vec![(arm, native.clone())]),
        ("another kind of processor", vec![("base.apk", base.clone()), (other, Apk::part(Some("config.x86_64")))]),
        (".obb", vec![("base.apk", base.clone()), ("main.obb", base.clone())]),
        ("two base APKs", vec![("base.apk", base.clone()), ("other.apk", base.clone())]),
        ("same part twice", vec![("base.apk", base.clone()), ("a.apk", Apk::part(Some("a"))), ("b.apk", Apk::part(Some("a")))]),
        ("mixes different apps", vec![("base.apk", base.clone()), (arm, native.clone().saying("Code(0x0101021b)=7", "Code(0x0101021b)=8"))]),
        ("mixes different apps", vec![("base.apk", base.clone()), (arm, signer(&native, &"c".repeat(64)))]),
        ("was changed after it was signed", vec![("base.apk", signer(&base, "changed"))]),
        ("only has an old kind of signature", vec![("base.apk", signer(&base, "old"))]),
        ("exactly one signer", vec![("base.apk", signer(&base, "none"))]),
        ("strange name", vec![("base.apk", base.clone().saying("\"org.example.app\"", "\"../app\""))]),
        ("strange name", vec![("base.apk", base.clone()), (arm, native.clone().saying("\"config.arm64_v8a\"", "\"a/b\""))]),
        ("no version", vec![("base.apk", base.clone().saying("versionCode", "other"))]),
        ("a preparation step failed", vec![("base.apk", base.clone().without("dump"))]),
        ("too many parts", (0..9).map(|i| (["1.apk", "2.apk", "3.apk", "4.apk", "5.apk", "6.apk", "7.apk", "8.apk", "9.apk"][i], base.clone())).collect()),
    ];
    for (number, (complaint, parts)) in cases.iter().enumerate() {
        place.bundle("bad.apkm", &parts.iter().map(|(n, a)| (*n, a)).collect::<Vec<_>>());
        place.bad(&["unpack", "bad.apkm", &format!("out{number}")], complaint);
    }
    place.save("bad.apkm", "not an archive");
    place.bad(&["unpack", "bad.apkm", "out"], "not an Android app");
    place.bad(&["unpack", "nothing", "out"], "not an Android app");
    place.bad(&["prepare", "out", "app"], "has no app");
}

#[test]
fn apps_that_cannot_work_are_refused() {
    let place = Place::new();
    let loading = zip(&[("org/example/Game.class", &class("java/lang/System"))]);
    let plain = Apk::base().with("classes.dex", dex(&[("org/example/Game", &[("start", "([BLjava/lang/String;)V", NATIVE), ("stop", "()V", NATIVE)])])).with("guest.jar", loading.clone());
    let lib = |abi: &str| Apk::part(Some("extra")).with(&format!("lib/{abi}/liba.so"), elf(183));
    let main = lib("arm64-v8a").with("lib/arm64-v8a/libmain.so", elf(183));
    // An app without Unity starts with its largest library.
    let game = lib("arm64-v8a").with("lib/arm64-v8a/libbig.so", [elf(183), vec![0; 64]].concat());
    let cases: Vec<(&str, Apk, Apk)> = vec![
        ("no native code", plain.clone(), Apk::part(Some("extra"))),
        ("only has code for x86 and x86_64", plain.clone().with("lib/x86/liba.so", elf(3)), lib("x86_64")),
        ("no native methods", plain.clone().with("classes.dex", dex(&[("org/example/Game", &[])])), game.clone()),
        ("unsupported DEX", plain.clone().with("classes.dex", b"dex\n999".to_vec()), game.clone()),
        ("defines a class twice", plain.clone().with("classes2.dex", dex(&[("org/example/Game", &[])])), game.clone()),
        ("lost some of the app's classes", plain.clone().with("guest.jar", zip(&[("a.txt", b"")])), game.clone()),
        ("damaged class file", plain.clone().with("guest.jar", zip(&[("org/example/Game.class", b"no")])), game.clone()),
        ("does not load its native code", plain.clone().with("guest.jar", zip(&[("org/example/Game.class", &class("java/lang/Object"))])), game.clone()),
        ("in an unsupported way", plain.clone().with("guest.jar", zip(&[("org/example/Game.class", &class("java/lang/Runtime"))])), game.clone()),
        ("no guest.jar", plain.clone().without("guest.jar"), game.clone()),
        ("cannot connect", plain.clone(), main),
    ];
    for (number, (complaint, base, extra)) in cases.iter().enumerate() {
        let complaint = if *complaint == "cannot connect" { "no native methods that DroidBridge can connect" } else { complaint };
        place.bundle("app.apkm", &[("base.apk", base), ("extra.apk", extra)]);
        place.good(&["unpack", "app.apkm", &format!("apks{number}")]);
        place.bad(&["prepare", &format!("apks{number}"), &format!("app{number}")], complaint);
    }
    place.bundle("app.apkm", &[("base.apk", &plain), ("extra.apk", &game)]);
    place.good(&["unpack", "app.apkm", "apks"]);
    let missing = place.command(&["prepare", "apks", "failed"]).env("STAND_IN", "libmagic.so").output().unwrap();
    assert!(String::from_utf8_lossy(&missing.stderr).contains("needs Android's libmagic.so"));
    let said = place.good(&["prepare", "apks", "app"]);
    assert!(said.contains("Starting it with libbig.so") && said.contains("Connected 1 of its 2 native methods"), "{said}");
}

#[test]
fn only_as_many_native_methods_as_fit_are_connected() {
    let place = Place::new();
    let names: Vec<String> = (0..40).map(|i| format!("org/example/C{i:02}")).collect();
    let methods: Vec<String> = (0..5).map(|i| format!("m{i}")).collect();
    let methods: Vec<common::Method> = methods.iter().map(|m| (m.as_str(), "()V", NATIVE)).collect();
    let classes: Vec<_> = names.iter().map(|n| (n.as_str(), &methods[..])).collect();
    let files: Vec<_> = names.iter().map(|n| (format!("{n}.class"), class("java/lang/System"))).collect();
    let jar = zip(&files.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>());
    place.bundle("app.apkm", &[("base.apk", &Apk::base().with("classes.dex", dex(&classes)).with("guest.jar", jar)), ("extra.apk", &Apk::part(Some("extra")).with("lib/arm64-v8a/liba.so", elf(183)))]);
    place.good(&["unpack", "app.apkm", "apks"]);
    assert!(place.good(&["prepare", "apks", "app"]).contains("Connected 128 of its 200 native methods"));
}

#[test]
fn running_ends_as_the_app_or_the_window_does() {
    let place = Place::prepared();
    let run = |mode: &str, window: &str, more: &[&str]| {
        let done = place.command(&[&["run", "app", "--log", "log"], more].concat()).env("STAND_IN", mode).env("STAND_IN_WINDOW", window).output().unwrap();
        (done.status.code().unwrap(), String::from_utf8(done.stdout).unwrap(), String::from_utf8(done.stderr).unwrap(), place.text("log"))
    };
    let (code, _, _, log) = run("", "", &["--title", "A game", "--size", "800x600", "--skip-library", "one", "--skip-library", "two", "--activity", "a.b.C"]);
    assert_eq!(code, 0);
    for part in ["window: A game 800 600", "-Dddb.display=800x600", "-Dddb.activity=a.b.C", "-Dddb.skipLibraries=one,two", "org.example.app libmain.so", "--unshare-net --setenv ANDROID_ROOT", "no sound: hidden"] { assert!(log.contains(part), "{part}: {log}"); }
    assert!(place.at("save").is_dir());
    assert_eq!(fs::metadata(place.at("log")).unwrap().permissions().mode() & 0o777, 0o600);
    // The window closes, and the app fails because of that.
    assert_eq!((run("stay", "close", &[]).0, run("late", "close", &[]).0), (0, 0));
    let (code, _, said, _) = run("crash", "", &[]);
    assert_eq!((code, said.as_str()), (3, "The app stopped: a missing thing\n"));
    assert!(run("exception", "", &[]).2.contains("java.lang.Error: only this"));
    let (code, _, said, _) = run("no-service", "", &[]);
    assert!(code == 3 && said.contains("a bad signature"));
    let (code, _, said, log) = run("stay", "fail", &[]);
    assert!(code == 1 && said.contains("The app's window stopped: no display") && log.contains("no display"));
    // The app ends well when its window is gone, and may be the first to end.
    for app in ["", "stay"] {
        let (code, _, said, _) = run(app, "crash", &[]);
        assert!(code == 1 && said.contains("The app's window"), "{app}: {code} {said}");
    }
    let without = place.command(&["run", "app"]).env("STAND_IN", "crash").output().unwrap();
    assert!(String::from_utf8_lossy(&without.stderr).contains("Use --log FILE"));
    let nowhere = place.command(&["run", "app", "--log", "no/such/place"]).output().unwrap();
    assert!(nowhere.status.success() && String::from_utf8_lossy(&nowhere.stderr).contains("no/such/place"));
    assert_eq!(place.left_over(), 0);
}

#[test]
fn nothing_keeps_running() {
    let place = Place::prepared();
    // Each takes the five seconds that the app gets to finish, so all at once.
    std::thread::scope(|scope| for signal in ["TERM", "INT", "HUP", "KILL"] { let place = &place; scope.spawn(move || ends_everything(place, signal)); });
}

fn ends_everything(place: &Place, signal: &str) {
    let tmp = place.at(&format!("tmp-{signal}"));
    fs::create_dir(&tmp).unwrap();
    let folders = || fs::read_dir(&tmp).unwrap().flatten().map(|d| d.path()).collect::<Vec<_>>();
    let mut run = place.command(&["run", "app", "--save", &format!("save-{signal}")]).env("TMPDIR", &tmp).env("STAND_IN", "children").spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    let child = loop {
        assert!(Instant::now() < end);
        let text: String = folders().iter().filter_map(|d| fs::read_to_string(d.join("app.log")).ok()).collect();
        if let Some(id) = text.lines().find_map(|l| l.strip_prefix("child: ")) { break id.to_string(); }
        sleep(Duration::from_millis(20));
    };
    let parts: Vec<String> = String::from_utf8(Command::new("pgrep").args(["-P", &run.id().to_string()]).output().unwrap().stdout).unwrap().lines().map(String::from).collect();
    assert!(alive(&child) && parts.len() == 3, "{parts:?}");
    assert!(Command::new("kill").args([&format!("-{signal}"), &run.id().to_string()]).status().unwrap().success());
    let status = run.wait().unwrap();
    sleep(Duration::from_millis(200));
    assert!(!parts.iter().any(|id| alive(id)), "{signal}: something still runs");
    if signal == "KILL" {
        // What the bridge started is in the sandboxes, which end by themselves. This one is not.
        assert!(Command::new("kill").args(["-KILL", &child]).status().unwrap().success());
    } else {
        assert!(status.success() && !alive(&child) && folders().is_empty(), "{signal}");
    }
}

#[test]
fn the_app_gets_what_its_launcher_gives() {
    let place = Place::prepared();
    place.save("patch.so", b"\x7fELFpatch");
    let done = place.command(&["run", "app", "--patch", "patch.so", "--option", "fast", "--log", "log"]).env("STAND_IN", "patch").output().unwrap();
    assert!(done.status.success(), "{}", place.text("log"));
    assert_eq!(done.stdout, b"hello from the patch\n");
    assert!(place.text("log").contains(&format!("patch: {:?}", b"\x7fELFpatch")));

    place.save("google", "first");
    let mut run = place.command(&["run", "app", "--google", "google", "--host", "localhost", "--host", "no-such-host.invalid", "--save", "elsewhere", "--log", "log"]).env("STAND_IN", "files").spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while !fs::read_dir(place.at("tmp")).unwrap().flatten().any(|d| d.path().join("seen").exists()) { assert!(Instant::now() < end); sleep(Duration::from_millis(20)); }
    assert!(!place.at("google").exists());
    place.save("google", "second");
    assert!(run.wait().unwrap().success());
    let log = place.text("log");
    for part in ["google: first", "google: second", "hosts: 127.0.0.1 localhost\n", "/system/etc/hosts"] { assert!(log.contains(part), "{part}: {log}"); }
    assert!(!log.contains("--unshare-net --setenv ANDROID_ROOT") && log.contains(&format!("--bind {} /tmp", place.at("elsewhere").display())));
    place.bad(&["run", "app", "--patch", "nothing.so"], "nothing.so");
    place.bad(&["run", "nothing"], "No such file");
}

/// The app's side: it waits for a word of Java in the shared memory, and answers there.
const APP: &str = r#"
#include <stdio.h>
#include <string.h>
#include <unistd.h>
int main(int count, char **args) {
    char word[8] = "", link[64] = "";
    if (strcmp(args[count - 1], "/fixture/calls_guest") || readlink("/proc/self/fd/4", link, 63) < 5 || strncmp(link, "pipe:", 5)) return 2;
    while (strcmp(word, "java")) { if (pread(5, word, 5, 1L << 48) != 5) return 3; usleep(1000); }
    if (access("/data/user", W_OK) || access("/fixture/base.apk", R_OK)) return 4;
    // They say which drivers the computer has.
    if (!access("/proc/self/stat", R_OK) && (fopen("/proc/misc", "r") || fopen("/proc/modules", "r"))) return 7;
    fputs("the app is here\n", stderr);
    if (pwrite(5, "app", 4, (1L << 48) + 4096) != 4) return 5;
    if (pread(5, word, 5, (1L << 48) + 8192) == 5 && !strcmp(word, "fail")) return 6;
    for (;;) pause();
}
"#;

#[test]
fn both_sides_meet_in_memory() {
    let place = Place::prepared();
    place.save("app.c", APP);
    let built = Command::new("cc").args(["-static", "-o", "rt/bin/qemu-aarch64", "app.c"]).current_dir(place.0.path()).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    for name in ["bin/linker64", "lib64/bionic/libc.so", "lib64/bionic/libdl.so", "lib64/bionic/libm.so"] { place.save(&format!("rt/bionic/{name}"), ""); }
    let run = |how: &str| { place.save("app/boot/how", how); place.command(&["run", "app", "--save", "kept", "--log", "log"]).env("DDB_CALLS", "1").output().unwrap() };
    // Java ends well, Java fails, the app's side fails.
    for (how, status) in [("", Some(0)), ("crash", Some(3)), ("app-fails", Some(3))] {
        let done = run(how);
        let log = place.text("log");
        assert_eq!(done.status.code(), status, "{how}: {log}{}", String::from_utf8_lossy(&done.stderr));
        for part in ["the app is here", "Java heard from the app", "-Dddb.calls=true", "-Dddb.dataRoot=/data/user/0"] { assert!(log.contains(part), "{how}, {part}: {log}"); }
    }
    assert!(place.at("kept/from-java").exists() && place.left_over() == 0);
}

const PULSE: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static int writes;
void *pa_simple_new(const char *server, const char *name, int direction, const char *device, const char *stream, const unsigned *format, const void *map, const unsigned *buffer, int *error) {
    if (device && !strcmp(device, "broken")) { *error = 5; return 0; }
    FILE *out = fopen(getenv("PULSE_OUT"), "a");
    if (!out) { *error = 6; return 0; }
    fprintf(out, "open %s %d %s format %u rate %u channels %u target %u\n", name, direction, device ? device : "default", format[0], format[1], *(const unsigned char *)(format + 2), buffer[1]);
    return out;
}
int pa_simple_write(void *stream, const short *data, size_t size, int *error) {
    fprintf(stream, "write %zu %d\n", size, data[0]);
    fflush(stream);
    return ++writes == 3 ? -1 : 0;
}
void pa_simple_free(void *stream) { fputs("close\n", stream); fclose(stream); }
"#;

#[test]
fn sound_is_played_on_the_chosen_device() {
    let place = Place::prepared();
    place.save("pulse.c", PULSE);
    fs::create_dir_all(place.at("lib")).unwrap();
    assert!(Command::new("cc").args(["-shared", "-fPIC", "-o"]).arg(place.at("lib/libpulse-simple.so.0")).arg(place.at("pulse.c")).status().unwrap().success());
    place.script("tools/pactl", r#"printf 'Sink #1\n\tName: speakers\n\tDescription: The speakers\n'"#);
    place.script("tools/zenity", r#"echo "$@" > "$HOME/asked"; echo speakers"#);
    fs::create_dir_all(place.at("home/.config/droidbridge")).unwrap();
    place.save("home/.config/droidbridge/audio-device", "broken\n");
    place.save("home/.config/droidbridge/audio-volume", "100\n");
    let path = format!("{}:{}", place.at("tools").display(), std::env::var("PATH").unwrap());
    let run = |mode: &str| {
        let mut command = place.command(&["run", "app", "--title", "Loud", "--log", "log"]);
        assert!(command.env_remove("DDB_HIDDEN").env("PATH", &path).env("STAND_IN", mode).env("LD_LIBRARY_PATH", place.at("lib")).env("PULSE_OUT", place.at("sound")).status().unwrap().success());
        place.text("log")
    };
    let log = run("sound");
    let sound = place.text("sound");
    for part in ["cannot open broken: error 5", "playing 48000 Hz, 2 channels on the default device", "the audio server ended the stream", "playing 48000 Hz, 2 channels on speakers"] { assert!(log.contains(part), "{part}: {log}"); }
    assert!(sound.starts_with("open Loud 1 default format 3 rate 48000 channels 2 target 9600\nwrite 9600 4112\n"), "{sound}");
    assert!(sound.contains("open Loud 1 speakers ") && sound.contains("close\n"), "{sound}");
    // Up from the most does nothing, and down is one step.
    assert_eq!((place.text("home/.config/droidbridge/audio-volume"), place.text("home/.config/droidbridge/audio-device")), ("95\n".into(), "speakers\n".into()));
    assert!(place.text("home/asked").contains("TRUE default System default FALSE speakers The speakers"));
    fs::remove_file(place.at("sound")).unwrap();
    fs::create_dir(place.at("sound")).unwrap();
    assert!(run("sound").contains("cannot open the default device: error 6"));
    assert!(run("noise").contains("sound stopped: bad audio block"));
    // Without the device list, and hidden.
    let hidden = place.command(&["run", "app", "--log", "log"]).env("PATH", place.path_without("pactl")).env("STAND_IN", "sound").status().unwrap();
    assert!(hidden.success() && place.text("log").contains("cannot list devices") && place.text("log").contains("sound arrived: 48000 Hz, 2 channels"));
}

impl Place {
    /// A folder with only the programs that running needs, without one of them.
    fn path_without(&self, missing: &str) -> PathBuf {
        let folder = self.at(&format!("without-{missing}"));
        fs::create_dir(&folder).unwrap();
        for name in ["bwrap", "prlimit", "setpriv", "taskset", "timeout", "sh", "true"] {
            if name == missing { continue; }
            let real = std::env::split_paths(&std::env::var_os("PATH").unwrap()).map(|p| p.join(name)).find(|p| p.exists()).unwrap();
            symlink(real, folder.join(name)).unwrap();
        }
        folder
    }
}

#[test]
fn missing_programs_are_named() {
    let place = Place::new();
    for (name, package) in [("bwrap", "bubblewrap"), ("setpriv", "util-linux")] {
        let done = place.command(&["unpack", "x", "y"]).env("PATH", place.path_without(name)).output().unwrap();
        assert!(String::from_utf8_lossy(&done.stderr).contains(&format!("Please install {package}.")));
    }
    let folder = place.path_without("bwrap ");
    fs::remove_file(folder.join("bwrap")).unwrap();
    place.script("without-bwrap /bwrap", "echo not here >&2; exit 1");
    let done = place.command(&["unpack", "x", "y"]).env("PATH", folder).output().unwrap();
    assert!(String::from_utf8_lossy(&done.stderr).contains("does not allow sandboxes: not here"));
    fs::remove_file(place.at("rt/runtime/supervisor")).unwrap();
    place.bad(&["unpack", "x", "y"], "only works inside DroidBridge's runtime folder");
}

#[test]
fn open_keeps_the_app_for_next_time() {
    let place = Place::prepared();
    place.good(&["extract", "apks", "work"]);
    place.bad(&["extract", "apks", "work"], "exists already");
    place.save("work/base.apk/res/icon.png", "another picture");
    place.good(&["diff", "apks", "work", "icon.patch"]);
    let first = place.good(&["open", "good.apkm"]);
    assert!(first.contains("Converting its Java code"));
    assert_eq!(place.good(&["open", "good.apkm"]), "Unpacking\n");
    let patched = place.good(&["open", "good.apkm", "--patch", "icon.patch"]);
    assert!(patched.contains("Patching\n") && patched.contains("Converting its Java code"));
    let kept = place.at("home/.local/share/droidbridge").join(format!("org.example.app-{}", "a".repeat(16)));
    let names: Vec<_> = fs::read_dir(&kept).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names.len(), 3, "{names:?}"); // Two versions and the save.
    assert!(names.contains(&"7".into()) && names.contains(&"save".into()));
    let elsewhere = place.command(&["open", "good.apkm"]).env("XDG_DATA_HOME", place.at("data")).status().unwrap();
    assert!(elsewhere.success() && place.at("data/droidbridge").is_dir());
    // A patched app says who made it and who signed it now.
    place.good(&["patch", "apks", "patched", "icon.patch"]);
    let app = place.text("patched/app");
    assert!(app.contains(&format!("signer={}\noriginal_signer={}\n", "b".repeat(64), "a".repeat(64))) && !place.at("patched/key").exists());
    place.bad(&["patch", "apks", "patched", "icon.patch"], "exists already");
    place.bad(&["patch", "patched", "again", "icon.patch"], "not the file that the patch was made for");
    place.bad(&["diff", "patched", "work", "x"], "not from a patched one");
    place.bad(&["diff", "apks", "nothing", "x"], "nothing");
    fs::create_dir(place.at("work/strange")).unwrap();
    place.bad(&["diff", "apks", "work", "x"], "not one of the app's APKs");
    place.bad(&["run", "app", "--patch", "icon.patch"], "before preparing the app");
}

#[test]
fn a_patch_that_cannot_be_signed_leaves_nothing() {
    let place = Place::prepared();
    place.good(&["extract", "apks", "work"]);
    fs::remove_file(place.at("work/base.apk/res/icon.png")).unwrap();
    place.save("work/base.apk/new.txt", "new");
    let said = place.good(&["diff", "apks", "work", "p"]);
    assert_eq!(said, "Added base.apk/new.txt\nRemoved base.apk/res/icon.png\n");
    fs::remove_file(place.at("rt/jre/bin/keytool")).unwrap();
    place.bad(&["patch", "apks", "patched", "p"], "a preparation step failed");
    assert!(!place.at("patched").exists());
}

#[test]
fn requests_are_checked() {
    let place = Place::new();
    assert_eq!(place.good(&["--version"]), format!("DroidBridge {}\n", env!("CARGO_PKG_VERSION")));
    assert!(place.good(&["--help"]).starts_with("Usage: ") && place.good(&["-h"]).starts_with("Usage: "));
    for args in [&[][..], &["nothing"], &["inspect"], &["prepare", "one"]] { place.bad(args, "Usage: "); }
    let odd = Command::new(place.at("rt/bin/droidbridge")).arg(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(b"\xff")).output().unwrap();
    assert!(String::from_utf8_lossy(&odd.stderr).contains("must be UTF-8"));
}
