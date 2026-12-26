"""Generate, sign, and exercise only APKs authored entirely in this test."""
import hashlib
import fcntl
import os
from pathlib import Path
import random
import selectors
import struct
import subprocess
import sys
import zipfile

stage, reader, aapt, signer, platform, native, characterize_only = sys.argv[1:]
stage = Path(stage)
classpath = os.pathsep.join((str(stage / "classes"), signer))


def invoke(*argv):
    return subprocess.run(argv, capture_output=True, check=True, timeout=90)


def fixture(name, pkg, version, major, attrs, files, key="A"):
    xml = stage / f"{name}.xml"
    xml.write_text(
        f'<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{pkg}" '
        f'android:versionCode="{version}" android:versionCodeMajor="{major}" {attrs}>'
        '<uses-sdk android:minSdkVersion="24" android:targetSdkVersion="35"/>'
        '<application android:hasCode="false"/></manifest>',
        encoding="utf-8",
    )
    unsigned = stage / f"{name}-unsigned.apk"
    invoke(aapt, "link", "-I", platform, "--manifest", str(xml), "-o", str(unsigned))
    with zipfile.ZipFile(unsigned, "a", compression=zipfile.ZIP_STORED) as apk:
        for dest, data in files.items():
            apk.writestr(dest, data)
    signed = stage / f"{name}.apk"
    invoke(
        "java", "-jar", signer, "sign", "--ks", str(stage / f"{key}.p12"),
        "--ks-pass", "pass:ddb-authored-only", "--ks-key-alias", "fixture",
        "--min-sdk-version", "24", "--v1-signing-enabled", "false",
        "--v2-signing-enabled", "true", "--v3-signing-enabled", "true",
        "--v4-signing-enabled", "false", "--out", str(signed), str(unsigned),
    )
    return signed


def bundle(name, members, corrupt_certified_byte=False):
    bundle_dir = stage / name
    bundle_dir.mkdir(mode=0o700)
    pak = bundle_dir / "fixture.apkm"
    with zipfile.ZipFile(pak, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=1) as out:
        for member in members:
            if corrupt_certified_byte and member.name == "base.apk":
                data = member.read_bytes()
                i = data.index(b"base")
                out.writestr(member.name, data[:i] + bytes([data[i] ^ 1]) + data[i + 1 :])
            else:
                out.write(member, member.name)
    pak.chmod(0o400)
    return pak, [
        "java", "-XX:ActiveProcessorCount=2", "-Xmx256m", "-cp", classpath, "SignedAssetService", "--pipes",
        reader, str(pak), "ddb.installproof", "arm64-v8a", *[p.name for p in members],
    ]


for key in ("A", "B"):
    invoke(
        "keytool", "-genkeypair", "-storetype", "PKCS12", "-keystore", str(stage / f"{key}.p12"),
        "-storepass", "ddb-authored-only", "-keypass", "ddb-authored-only", "-alias", "fixture",
        "-keyalg", "RSA", "-keysize", "2048", "-dname", f"CN=DDB Authored Install {key}", "-validity", "2",
    )

package = "ddb.installproof"
base = fixture("base", package, 7, 3, 'android:requiredSplitTypes="base__abi"', {"assets/base.txt": b"base"})
bulk = random.Random(3405).randbytes(40 * 1024 * 1024)
digest = hashlib.sha256(bulk).hexdigest()
asset_files = {"assets/split/only.txt": b"LDDB!", "assets/split/bulk.bin": bulk}
data = fixture("data", package, 7, 3, 'split="config.assets"', asset_files)
del bulk, asset_files

# This read-only verifier fixture needs a genuine ELF class/machine header,
# not executable Android instructions. It supplies exactly the required ABI.
elf = bytearray(64)
elf[:7] = b"\x7fELF\x02\x01\x01"
struct.pack_into("<HHI", elf, 16, 3, 183, 1)
abi = fixture("abi", package, 7, 3, 'split="config.arm64_v8a" android:splitTypes="base__abi"',
              {"lib/arm64-v8a/libddb-fixture.so": bytes(elf)})
other_pkg = fixture("other-pkg", "ddb.notours", 7, 3, 'split="config.assets"', {})
wrong_version = fixture("wrong-version", package, 8, 3, 'split="config.assets"', {})
wrong_major = fixture("wrong-major", package, 7, 4, 'split="config.assets"', {})
another_config = fixture("duplicate", package, 7, 3, 'split="config.assets"', {})
wrong_config = fixture("wrong-config", package, 7, 3,
                       'split="config.assets" configForSplit="not-installed-feature"', {})
bad_signed = fixture("bad-signer", package, 7, 3, 'split="config.assets"', {}, key="B")
ambiguous = fixture("overlap", package, 7, 3, 'split="config.overlap"', {"assets/base.txt": b"same?"})

for case, members, corrupted in (
    ("wrong-package", [base, abi, other_pkg], False),
    ("different-version", [base, abi, wrong_version], False),
    ("different-major", [base, abi, wrong_major], False),
    ("missing-required-abi", [base, data], False),
    ("duplicate-config", [base, abi, data, another_config], False),
    ("missing-config-owner", [base, abi, wrong_config], False),
    ("different-signer", [base, abi, bad_signed], False),
    ("asset-overlap", [base, abi, ambiguous], False),
    ("changed-signed-byte", [base, abi], True),
):
    _package, cmd = bundle(case, members, corrupted)
    p = subprocess.run(cmd, input=b"", capture_output=True, timeout=90)
    assert p.returncode != 0 and not p.stdout and b"pipe" not in p.stderr.lower(), (case, p.stderr)
    print(f"Signed admission refused: {case}", flush=True)

signed_bundle, cmd = bundle("verified-positive", [data, base, abi])
if characterize_only == "1":
    command = ["java", "-Xmx256m", "-cp", classpath, "SignedAssetWireTest", reader,
               str(signed_bundle), "ddb.installproof", "arm64-v8a", digest,
               data.name, base.name, abi.name]
    result = subprocess.run(command, check=True, timeout=90)
    sys.exit(result.returncode)
assert characterize_only == "0"


def spawn_with_ends(argv, directions):
    # Use fixed high duplicates only for shell exec setup, then close them in
    # the child. No shell interpolates request values or fixture executable paths.
    high = [fcntl.fcntl(fd, fcntl.F_DUPFD_CLOEXEC, 20) for fd, _ in directions]
    redir = " ".join(f"{i+3}{'<' if read else '>'}&{high[i]}"
                     for i, (_, read) in enumerate(directions))
    discard = " ".join(f"{fd}>&-" for fd in high)
    try:
        return subprocess.Popen(["bash", "-c", f'exec {redir}; exec {discard}; exec "$@"', "ddb-pipes", *argv],
                                pass_fds=high, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    finally:
        for fd in high:
            os.close(fd)


def read_exact(fd, count):
    result = bytearray()
    with selectors.DefaultSelector() as ready:
        ready.register(fd, selectors.EVENT_READ)
        while len(result) < count:
            assert ready.select(timeout=30), "signed pipe response timed out"
            chunk = os.read(fd, count - len(result))
            assert chunk, "truncated signed pipe response"
            result.extend(chunk)
    return bytes(result)


def reject_replay(cross_peer):
    # Exercise the broker directly, bypassing the ABI's local token checks.
    pipes = [os.pipe2(os.O_CLOEXEC) for _ in range(4)]
    a, ar, b, br = pipes
    broker = spawn_with_ends(cmd, [(a[0], True), (ar[1], False), (b[0], True), (br[1], False)])
    try:
        for request, reply in ((a, ar), (b, br)):
            assert read_exact(reply[0], 8) == b"DDBAST02"
            os.write(request[1], b"\x05\x00\x05split")
        first = read_exact(ar[0], 4)
        second = read_exact(br[0], 4)
        assert first != second and all(int.from_bytes(i, "big") for i in (first, second))
        if cross_peer:
            os.write(b[1], b"\x06" + first)
        else:
            os.write(b[1], b"\x08" + second)
            assert read_exact(br[0], 1) == b"\x01"
            os.write(b[1], b"\x06" + second)
        os.write(a[1], b"\x00")
        assert read_exact(ar[0], 1) == b"\x01"
        _, error = broker.communicate(timeout=15)
        assert broker.returncode != 0 and b"unknown local directory handle" in error, error
    finally:
        if broker.poll() is None:
            broker.kill()
            broker.wait(timeout=3)
        for pair in pipes:
            for fd in pair:
                os.close(fd)


reject_replay(True)
reject_replay(False)
print("Signed pipes refused cross-peer and closed directory handles", flush=True)

created = [os.pipe2(os.O_CLOEXEC) for _ in range(4)]
j_req, j_repl, n_req, n_repl = created
still_owned = {fd for pair in created for fd in pair}


def release(*fds):
    for fd in fds:
        if fd in still_owned:
            os.close(fd)
            still_owned.remove(fd)


children = []
try:
    broker = spawn_with_ends(cmd, [(j_req[0], True), (j_repl[1], False), (n_req[0], True), (n_repl[1], False)])
    children.append(broker)
    release(j_req[0], j_repl[1], n_req[0], n_repl[1])
    with selectors.DefaultSelector() as ready:
        ready.register(broker.stdout, selectors.EVENT_READ)
        if not ready.select(timeout=90):
            raise RuntimeError("asset broker did not admit package by deadline")
        line = broker.stdout.readline()
        if line != b"DDB signed asset service ready\n":
            raise RuntimeError(f"broker not ready: {line!r} {broker.stderr.read().decode()}")
    jvm = spawn_with_ends(["java", "-cp", classpath, "SignedAssetClientTest", digest],
                          [(j_req[1], False), (j_repl[0], True)])
    children.append(jvm)
    release(j_req[1], j_repl[0])
    native_peer = spawn_with_ends([native], [(n_req[1], False), (n_repl[0], True)])
    children.append(native_peer)
    release(n_req[1], n_repl[0])
    for child in (jvm, native_peer):
        out, err = child.communicate(timeout=90)
        assert child.returncode == 0, err.decode()
        print(out.decode().strip(), flush=True)
    assert broker.stdin is not None
    broker.stdin.close()
    assert broker.wait(timeout=15) == 0, broker.stderr.read().decode()
finally:
    release(*still_owned)
    for child in reversed(children):
        if child.poll() is None:
            child.kill()
        child.wait(timeout=3)
