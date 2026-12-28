//! Builds the runtime that AmongUsClip carries and packs it into the program.
//! Needs three folders or files that are not in the repository:
//!   DDB_BOOTSTRAP  target/bootstrap/install, from tools/bootstrap/run.sh
//!   DDB_BIONIC     the Android runtime folder with libm, from tools/bionic-probe
//!   DDB_JDK        the Temurin JDK archive pinned below; its Java runs anywhere
//! AMONGUSCLIP_FEED and AMONGUSCLIP_KEY (hex) say where updates of the program
//! come from. Without them it does not update itself.
use sha2::Digest;
use std::{env, ffi::OsStr, fs, os::unix::{fs::{symlink, PermissionsExt}, process::CommandExt}, path::{Path, PathBuf}, process::Command};

const JDK: &str = "bb8a93f9";
const MODULES: &str = "java.base,java.logging,java.xml,java.sql,java.naming,java.management,java.net.http,jdk.unsupported,jdk.crypto.ec,jdk.zipfs";

/// The build tools call `unshare -Urn -- COMMAND`. Some distributions only let
/// bwrap make user namespaces, so this program stands in for unshare.
fn unshare() -> ! {
    let args: Vec<_> = env::args_os().skip(1).collect();
    assert!(args.len() > 2 && args[0] == "-Urn" && args[1] == "--");
    let args = &args[2..];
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
    println!("cargo:rerun-if-env-changed={name}");
    let path = env::var(name).unwrap_or_else(|_| panic!("set {name}; see clip/README.md"));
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
    let repo = fs::canonicalize("..").unwrap();
    let tools = repo.join("tools");
    for path in ["build.rs", "../tools/live-jni-bridge", "../tools/gles-probe", "../tools/managed-boot/api", "../tools/nested-apk-proof/src", "../compat", "../runtime", "../src"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let work = out.join("work");
    if work.exists() { fs::remove_dir_all(&work).unwrap(); }
    let p = work.join("payload");
    for folder in ["shim", "tmp", "jdk", "api", "payload/bin", "payload/java/broker", "payload/aapt/lib64", "payload/runtime"] { fs::create_dir_all(work.join(folder)).unwrap(); }
    symlink(env::current_exe().unwrap(), work.join("shim/unshare")).unwrap();
    env::set_var("PATH", format!("{}:{}", work.join("shim").display(), env::var("PATH").unwrap()));
    env::set_var("TMPDIR", work.join("tmp"));
    // Cargo's settings for this program do not apply to the parts.
    for (name, _) in env::vars() { if name.starts_with("CARGO_") && name != "CARGO_HOME" || ["RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTFLAGS", "TARGET", "HOST"].contains(&&*name) { env::remove_var(name); } }

    // Java
    let digest = format!("{:x}", sha2::Sha256::digest(fs::read(&jdk).unwrap()));
    assert!(digest.starts_with(JDK), "DDB_JDK is not the pinned JDK");
    run(Command::new("tar").arg("-xzf").arg(&jdk).arg("-C").arg(work.join("jdk")).arg("--strip-components=1"));
    let java = |name: &str| Command::new(work.join("jdk/bin").join(name));
    run(java("jlink").args(["--no-header-files", "--no-man-pages", "--strip-debug", "--add-modules", MODULES, "--output"]).arg(p.join("jre")));
    let mut api = Vec::new();
    for folder in ["tools/managed-boot/api", "runtime/android-threading/src", "runtime/android-package-assets/src"] { java_files(&repo.join(folder), &mut api); }
    api.sort();
    run(java("javac").args(["-source", "8", "-target", "8", "-Xlint:all,-options", "-Werror", "-d"]).arg(work.join("api")).args(&api));
    run(java("jar").args(["--create", "--date=2020-01-01T00:00:00Z", "--file"]).arg(p.join("java/compat.jar")).arg("-C").arg(work.join("api")).arg("."));
    let apksigner = b.join("android-15/lib/apksigner.jar");
    copy(&apksigner, p.join("java/apksigner.jar"));
    copy(b.join("dex2jvm.jar"), p.join("java/dex2jvm.jar"));
    let broker = ["VerifyNestedApk", "InstallIdentity", "SignedAssetService", "StageInstalledNative"].map(|n| tools.join(format!("nested-apk-proof/src/{n}.java")));
    run(java("javac").args(["-Xlint:all", "-Werror", "-cp"]).arg(&apksigner).arg("-d").arg(p.join("java/broker")).args(&broker));

    // The bridge between Java and the ARM64 side, and Android's own libraries
    let lld = b.join("rust/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld");
    let (rustc, qemu) = (b.join("rust/bin/rustc"), b.join("usr/bin/qemu-aarch64"));
    let tool = |path: &str| { let mut c = Command::new("bash"); c.arg(repo.join(path)); c };
    run(tool("tools/live-jni-bridge/build-installed-native.sh").arg(b.join("usr/aarch64-linux-gnu")).arg(b.join("usr/lib/x86_64-linux-gnu/libLLVM.so.19.1"))
        .args([&lld, &rustc, &work.join("native"), &bionic]));
    for name in ["supervisor", "libddb_live_jni.so", "bionic_jni_harness"] { copy(work.join("native").join(name), p.join("runtime").join(name)); }
    run(Command::new("strip").args([p.join("runtime/supervisor"), p.join("runtime/libddb_live_jni.so")]));
    let surface = work.join("surface");
    run(tool("tools/live-jni-bridge/build-installed-surface.sh").args([&rustc, &lld, &bionic, &surface]).arg("--combined"));
    run(tool("compat/android-zlib/build.sh").args([&rustc, &lld, &qemu, &bionic, &surface]));
    let ndk = p.join("ndk");
    run(tool("tools/gles-probe/build-capture.sh").args([&surface, &ndk, &lld, &bionic]));
    // The live window's libEGL: its own frame calls first, then the common ones.
    let clang = |source: &str, object: &Path| run(Command::new("clang").args(["--target=aarch64-linux-android", "-fPIC", "-ffreestanding", "-c"]).arg(repo.join(source)).arg("-o").arg(object));
    clang("tools/gles-probe/live-egl.c", &work.join("live-egl.o"));
    run(Command::new(&rustc).args(["--edition=2021", "--target=aarch64-linux-android", "--crate-type", "lib", "--emit=obj", "-D", "warnings", "-C", "panic=abort",
        "-C", "relocation-model=pic", "-C", "opt-level=2", "--cfg", "installed_surface", "--cfg", "installed_combined", "--crate-name", "ddb_egl_guest"])
        .arg(tools.join("gles-probe/src/egl_guest.rs")).arg("-o").arg(work.join("egl.o")));
    fs::remove_file(ndk.join("libEGL.so")).unwrap();
    run(Command::new(&lld).args(["-flavor", "gnu", "-shared", "--allow-multiple-definition", "-z", "defs", "--soname", "libEGL.so", "-o"]).arg(ndk.join("libEGL.so"))
        .args([work.join("live-egl.o"), work.join("egl.o"), ndk.join("libandroid.so"), bionic.join("lib64/bionic/libc.so"), bionic.join("lib64/bionic/libdl.so")]));
    for list in ["ndk-combined-v1.sha256", "inflate.sha256"] { fs::remove_file(ndk.join(list)).unwrap(); }
    run(Command::new("cp").arg("-r").arg(&bionic).arg(p.join("bionic")));

    // Programs for this computer
    copy(&qemu, p.join("bin/qemu-aarch64"));
    for name in ["aapt2", "NOTICE.txt", "lib64/libc++.so"] { if b.join("android-15").join(name).exists() { copy(b.join("android-15").join(name), p.join("aapt").join(name)); } }
    run(Command::new(b.join("rust/bin/cargo")).env("RUSTC", &rustc).args(["build", "--quiet", "--release", "--locked", "--offline", "--features", "nested-apk-stream", "--bin", "ddb-nested-apk-reader", "--manifest-path"])
        .arg(repo.join("Cargo.toml")).arg("--target-dir").arg(work.join("reader")));
    copy(work.join("reader/release/ddb-nested-apk-reader"), p.join("bin/ddb-nested-apk-reader"));
    run(Command::new("g++").args(["-std=c++17", "-O2", "-s", "-static-libstdc++", "-static-libgcc"]).arg(tools.join("gles-probe/replay.cpp")).arg("-o").arg(p.join("bin/viewer")).args(["-lEGL", "-lGLESv2", "-lX11"]));

    // Pack it the same way each time, so an unchanged runtime keeps its name.
    let mut archive = tar::Builder::new(Vec::new());
    archive.mode(tar::HeaderMode::Deterministic);
    archive.follow_symlinks(false);
    pack(&mut archive, &p, &p);
    let packed = zstd::bulk::Compressor::new(19).and_then(|mut z| { z.multithread(8)?; z.compress(&archive.into_inner()?) }).unwrap();
    fs::write(out.join("payload.id"), format!("{:x}", sha2::Sha256::digest(&packed)).split_at(16).0).unwrap();
    fs::write(out.join("payload.tar.zst"), packed).unwrap();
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
