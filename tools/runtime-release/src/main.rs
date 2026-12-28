//! Builds DroidBridge as one archive, with everything it needs to run an app: runtime-release OUT.tar.zst
//! Needs five folders or files that are not in the repository:
//!   DDB_BOOTSTRAP  target/bootstrap/install, from tools/bootstrap/run.sh
//!   DDB_BIONIC     the Android runtime folder with libm, from tools/bionic-probe
//!   DDB_JDK        the Temurin JDK archive pinned below; its Java runs anywhere
//!   DDB_AAPT2      aapt2-8.7.3-12006047-linux.jar and
//!   DDB_APKSIG     apksig-8.7.3.jar, both of com.android.tools.build in Google's
//!                  Maven repository. The ones in Android's SDK may not be shared.
use sha2::Digest;
use std::{env, ffi::OsStr, fs, os::unix::{fs::{symlink, PermissionsExt}, process::CommandExt}, path::{Path, PathBuf}, process::Command};

const JDK: &str = "bb8a93f9";
const AAPT2: &str = "028916a040b5";
const APKSIG: &str = "c070ed139462";
const MODULES: &str = "java.base,java.logging,java.xml,java.sql,java.naming,java.management,java.net.http,jdk.unsupported,jdk.crypto.ec,jdk.zipfs";

/// Keeps the folders of the computer that builds out of the programs: the
/// compiler otherwise writes the path of each source file into them.
fn hide_paths() -> Vec<String> {
    // The last match counts, so the more exact folder comes last.
    let repo = fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    vec![format!("--remap-path-prefix={}=/build", env::var("HOME").expect("HOME is not set")), format!("--remap-path-prefix={}=/droidbridge", repo.display())]
}

/// The licenses of the Rust crates that are built in, each text once.
fn rust_licenses(cargo: &Path, rustc: &Path, projects: &[(PathBuf, &str)], out: &Path) {
    let mut list = String::from("These Rust crates are part of the programs. Where there is a choice, any of the licenses can be used.\n\n");
    let mut texts: Vec<(String, Vec<String>)> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (manifest, target) in projects {
        let done = Command::new(cargo).env("RUSTC", rustc).args(["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", target, "--manifest-path"]).arg(manifest).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        let all: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
        for package in all["packages"].as_array().unwrap() {
            if package["source"].is_null() { continue; } // It is ours.
            let name = format!("{} {}", package["name"].as_str().unwrap(), package["version"].as_str().unwrap());
            if !seen.insert(name.clone()) { continue; }
            list += &format!("{name}: {} ({})\n", package["license"].as_str().expect("a crate names no license"), package["repository"].as_str().unwrap_or("crates.io"));
            add_texts(Path::new(package["manifest_path"].as_str().unwrap()).parent().unwrap(), &name, &mut texts);
        }
    }
    let rust = rustc.ancestors().nth(2).unwrap().join("share/doc/rust");
    list += "Rust's standard library: MIT OR Apache-2.0 (https://github.com/rust-lang/rust)\n";
    add_texts(&rust, "Rust's standard library", &mut texts);
    for (text, names) in &texts { list += &format!("\n{}\n{}\n\n{}\n", "=".repeat(72), names.join(", "), text.trim_end()); }
    fs::write(out, list).unwrap();
}
/// Also in the folders below, for code that a crate brings along.
fn license_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { license_files(&path, found); }
        else if path.extension().is_none_or(|e| e != "rs") && path.file_name().and_then(OsStr::to_str).is_some_and(|n| ["LICEN", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"].iter().any(|start| n.to_uppercase().starts_with(start))) { found.push(path); }
    }
}
fn add_texts(folder: &Path, name: &str, texts: &mut Vec<(String, Vec<String>)>) {
    let mut files = Vec::new();
    license_files(folder, &mut files);
    files.sort();
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        match texts.iter_mut().find(|t| t.0 == text) { Some(known) => if known.1.last().is_none_or(|n| n != name) { known.1.push(name.into()) }, None => texts.push((text, vec![name.into()])) }
    }
}

/// Stops the release if a file still names a folder of this computer.
fn check_paths(folder: &Path, private: &[String]) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_symlink() { continue; }
        if path.is_dir() { check_paths(&path, private); continue; }
        let data = fs::read(&path).unwrap();
        for name in private { assert!(!data.windows(name.len()).any(|w| w == name.as_bytes()), "{} contains the path {name}", path.display()); }
    }
}

/// The build tools call `unshare -Urn -- COMMAND`. Some distributions only let
/// bwrap make user namespaces, so this program stands in for unshare.
fn unshare() -> ! {
    let args: Vec<_> = env::args_os().skip(1).collect();
    assert!(args.len() > 2 && args[0] == "-Urn" && args[1] == "--");
    let mut args = args[2..].to_vec();
    match Path::new(&args[0]).file_name().and_then(OsStr::to_str) {
        Some("rustc") => args.extend(hide_paths().into_iter().map(Into::into)),
        Some("cargo") => env::set_var("CARGO_ENCODED_RUSTFLAGS", hide_paths().join("\x1f")),
        _ => {}
    }
    let args = &args[..];
    let error = match args.iter().position(|a| a == "bwrap") {
        Some(at) => {
            let all: Vec<&OsStr> = args[..=at].iter().map(|a| a.as_ref()).chain(["--unshare-net".as_ref()]).chain(args[at + 1..].iter().map(|a| a.as_ref())).collect();
            Command::new(all[0]).args(&all[1..]).exec()
        }
        None => Command::new("bwrap").args(["--unshare-user", "--unshare-net", "--dev-bind", "/", "/", "--"]).args(args).exec(),
    };
    panic!("bwrap: {error}");
}

fn input(name: &str) -> PathBuf {
    let path = env::var(name).unwrap_or_else(|_| panic!("set {name}; see tools/runtime-release/src/main.rs"));
    fs::canonicalize(&path).unwrap_or_else(|e| panic!("{name}={path}: {e}"))
}

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|e| panic!("{command:?}: {e}"));
    assert!(status.success(), "{command:?}: {status}");
}

fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) {
    let (from, to) = (from.as_ref(), to.as_ref());
    fs::copy(from, to).unwrap_or_else(|e| panic!("copy {} to {}: {e}", from.display(), to.display()));
}

fn java_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() { java_files(&path, found); } else if path.extension().is_some_and(|e| e == "java") { found.push(path); }
    }
}

fn main() {
    if env::args_os().next().is_some_and(|name| Path::new(&name).file_name() == Some("unshare".as_ref())) { unshare(); }
    let (b, bionic, jdk) = (input("DDB_BOOTSTRAP"), input("DDB_BIONIC"), input("DDB_JDK"));
    let (aapt2, apksig) = (input("DDB_AAPT2"), input("DDB_APKSIG"));
    let out = PathBuf::from(env::args_os().nth(1).expect("usage: runtime-release OUT.tar.zst"));
    let out = std::path::absolute(out).unwrap();
    let repo = fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap();
    let work = out.with_extension("work");
    if work.exists() { fs::remove_dir_all(&work).unwrap(); }
    let p = work.join("payload");
    for folder in ["shim", "tmp", "jdk", "api", "payload/bin", "payload/java/broker", "payload/aapt", "payload/licenses", "payload/runtime"] { fs::create_dir_all(work.join(folder)).unwrap(); }
    symlink(env::current_exe().unwrap(), work.join("shim/unshare")).unwrap();
    env::set_var("PATH", format!("{}:{}", work.join("shim").display(), env::var("PATH").unwrap()));
    env::set_var("TMPDIR", work.join("tmp"));
    // Cargo's settings for this program do not apply to the parts.
    for (name, _) in env::vars() { if name.starts_with("CARGO_") && name != "CARGO_HOME" || ["RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTFLAGS", "TARGET", "HOST"].contains(&&*name) { env::remove_var(name); } }

    // Java
    for (name, path, pin) in [("DDB_JDK", &jdk, JDK), ("DDB_AAPT2", &aapt2, AAPT2), ("DDB_APKSIG", &apksig, APKSIG)] {
        assert!(format!("{:x}", sha2::Sha256::digest(fs::read(path).unwrap())).starts_with(pin), "{name} is not the pinned file");
    }
    run(Command::new("tar").arg("-xzf").arg(&jdk).arg("-C").arg(work.join("jdk")).arg("--strip-components=1"));
    let java = |name: &str| Command::new(work.join("jdk/bin").join(name));
    run(java("jlink").args(["--no-header-files", "--no-man-pages", "--strip-debug", "--add-modules", MODULES, "--output"]).arg(p.join("jre")));
    let mut api = Vec::new();
    for folder in ["runtime/android/api", "runtime/android-threading/src", "runtime/android-package-assets/src"] { java_files(&repo.join(folder), &mut api); }
    api.sort();
    run(java("javac").args(["-source", "8", "-target", "8", "-Xlint:all,-options", "-Werror", "-d"]).arg(work.join("api")).args(&api));
    run(java("jar").args(["--create", "--date=2020-01-01T00:00:00Z", "--file"]).arg(p.join("java/compat.jar")).arg("-C").arg(work.join("api")).arg("."));
    copy(&apksig, p.join("java/apksig.jar"));
    copy(b.join("dex2jvm.jar"), p.join("java/dex2jvm.jar"));
    let broker = ["VerifyNestedApk", "InstallIdentity", "SignedAssetService", "StageInstalledNative", "ApkSign"].map(|n| repo.join(format!("runtime/packages/src/{n}.java")));
    run(java("javac").args(["-Xlint:all", "-Werror", "-cp"]).arg(&apksig).arg("-d").arg(p.join("java/broker")).args(&broker));

    // The bridge between Java and the ARM64 side, and Android's own libraries
    let lld = b.join("rust/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld");
    let (rustc, qemu) = (b.join("rust/bin/rustc"), b.join("usr/bin/qemu-aarch64"));
    let tool = |path: &str| { let mut c = Command::new("bash"); c.arg(repo.join(path)); c };
    run(tool("runtime/bridge/build-installed-native.sh").arg(b.join("usr/aarch64-linux-gnu")).arg(b.join("usr/lib/x86_64-linux-gnu/libLLVM.so.19.1"))
        .args([&lld, &rustc, &work.join("native"), &bionic]));
    for name in ["supervisor", "libddb_live_jni.so", "bionic_jni_harness"] { copy(work.join("native").join(name), p.join("runtime").join(name)); }
    run(Command::new("strip").args([p.join("runtime/supervisor"), p.join("runtime/libddb_live_jni.so")]));
    let surface = work.join("surface");
    run(tool("runtime/bridge/build-installed-surface.sh").args([&rustc, &lld, &bionic, &surface]).arg("--combined"));
    run(tool("compat/android-zlib/build.sh").args([&rustc, &lld, &qemu, &bionic, &surface]));
    let ndk = p.join("ndk");
    run(tool("runtime/graphics/build-capture.sh").args([&surface, &ndk, &lld, &bionic]));
    // The live window's libEGL: its own frame calls first, then the common ones.
    let clang = |source: &str, object: &Path| run(Command::new("clang").args(["--target=aarch64-linux-android", "-fPIC", "-ffreestanding", "-c"]).arg(repo.join(source)).arg("-o").arg(object));
    clang("runtime/graphics/live-egl.c", &work.join("live-egl.o"));
    run(Command::new(&rustc).args(hide_paths()).args(["--edition=2021", "--target=aarch64-linux-android", "--crate-type", "lib", "--emit=obj", "-D", "warnings", "-C", "panic=abort",
        "-C", "relocation-model=pic", "-C", "opt-level=2", "--cfg", "installed_surface", "--cfg", "installed_combined", "--crate-name", "ddb_egl_guest"])
        .arg(repo.join("runtime/graphics/src/egl_guest.rs")).arg("-o").arg(work.join("egl.o")));
    fs::remove_file(ndk.join("libEGL.so")).unwrap();
    run(Command::new(&lld).args(["-flavor", "gnu", "-shared", "--allow-multiple-definition", "-z", "defs", "--soname", "libEGL.so", "-o"]).arg(ndk.join("libEGL.so"))
        .args([work.join("live-egl.o"), work.join("egl.o"), ndk.join("libandroid.so"), bionic.join("lib64/bionic/libc.so"), bionic.join("lib64/bionic/libdl.so")]));
    for list in ["ndk-combined-v1.sha256", "inflate.sha256"] { fs::remove_file(ndk.join(list)).unwrap(); }
    run(Command::new("cp").arg("-r").arg(&bionic).arg(p.join("bionic")));

    // Programs for this computer
    copy(&qemu, p.join("bin/qemu-aarch64"));
    run(java("jar").arg("--extract").arg("--file").arg(&aapt2).args(["aapt2", "NOTICE"]).current_dir(p.join("aapt")));
    fs::set_permissions(p.join("aapt/aapt2"), fs::Permissions::from_mode(0o755)).unwrap();
    run(Command::new(b.join("rust/bin/cargo")).env("RUSTC", &rustc).env("CARGO_ENCODED_RUSTFLAGS", hide_paths().join("\x1f")).args(["build", "--quiet", "--release", "--locked", "--offline", "--features", "nested-apk-stream", "--bins", "--manifest-path"])
        .arg(repo.join("Cargo.toml")).arg("--target-dir").arg(work.join("reader")));
    for name in ["ddb-nested-apk-reader", "droidbridge"] { copy(work.join("reader/release").join(name), p.join("bin").join(name)); }
    run(Command::new("strip").arg(p.join("bin/droidbridge")));
    run(Command::new("g++").args(["-std=c++17", "-O2", "-s", "-static-libstdc++", "-static-libgcc"]).arg(repo.join("runtime/graphics/replay.cpp")).arg("-o").arg(p.join("bin/viewer")).args(["-lEGL", "-lGLESv2", "-lX11"]));

    // Licenses
    run(Command::new("cp").arg("-rT").arg(repo.join("tools/runtime-release/licenses")).arg(p.join("licenses")));
    for name in ["LICENSE", "THIRD_PARTY.md"] { copy(repo.join(name), p.join(name)); }
    copy(repo.join("tools/runtime-release/sources.lock"), p.join("licenses/sources.lock"));
    rust_licenses(&b.join("rust/bin/cargo"), &rustc, &[(repo.join("Cargo.toml"), "x86_64-unknown-linux-gnu"), (repo.join("compat/android-zlib/Cargo.toml"), "aarch64-linux-android")], &p.join("licenses/rust.txt"));
    for path in ["jre/legal/java.base/LICENSE", "bionic/NOTICE.html.gz", "aapt/NOTICE", "licenses/qemu/qemu.txt"] { assert!(p.join(path).exists(), "{path} is missing"); }

    check_paths(&p, &[env::var("HOME").unwrap(), repo.display().to_string(), work.display().to_string()]);

    // Pack it the same way each time, so an unchanged runtime keeps its name.
    let mut archive = tar::Builder::new(Vec::new());
    archive.mode(tar::HeaderMode::Deterministic);
    archive.follow_symlinks(false);
    pack(&mut archive, &p, &p);
    let packed = zstd::bulk::Compressor::new(19).and_then(|mut z| { z.multithread(8)?; z.compress(&archive.into_inner()?) }).unwrap();
    fs::write(&out, packed).unwrap();
    fs::remove_dir_all(&work).unwrap();
}

fn pack(archive: &mut tar::Builder<Vec<u8>>, root: &Path, folder: &Path) {
    let mut entries: Vec<_> = fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if !path.is_symlink() {
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode | 0o600)).unwrap();
        }
        archive.append_path_with_name(&path, path.strip_prefix(root).unwrap()).unwrap();
        if path.is_dir() && !path.is_symlink() { pack(archive, root, &path); }
    }
}
