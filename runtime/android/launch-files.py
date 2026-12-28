"""Bounded acquisition and no-clobber publication for the developer launcher."""
import contextlib
import ctypes
import os
import re
import shutil
import stat
import sys
import tempfile
import struct
from pathlib import Path

MAX_APK = 128 * 1024 * 1024

def snapshot(source, destination):
    flags = os.O_RDONLY | os.O_CLOEXEC | os.O_NONBLOCK | os.O_NOFOLLOW
    with os.fdopen(os.open(source, flags), "rb") as src:
        info = os.fstat(src.fileno())
        if not stat.S_ISREG(info.st_mode) or not (0 < info.st_size <= MAX_APK):
            raise ValueError("expected a bounded regular APK source")
        with open(destination, "xb") as out:
            remaining = MAX_APK
            while True:
                chunk = src.read(min(128 * 1024, remaining + 1))
                if not chunk:
                    break
                remaining -= len(chunk)
                if remaining < 0:
                    raise ValueError("APK source exceeded acquisition bound")
                out.write(chunk)
            os.fchmod(out.fileno(), 0o400)

MAX_ASSET_SET = 1792 * 1024 * 1024

def snapshot_set(directory, budget, *sources):
    budget = int(budget)
    if not MAX_APK < budget <= MAX_ASSET_SET or not 1 <= len(sources) <= 8:
        raise ValueError("invalid explicit asset-only split snapshot budget")
    directory = Path(directory)
    flags = os.O_RDONLY | os.O_CLOEXEC | os.O_NONBLOCK | os.O_NOFOLLOW
    with contextlib.ExitStack() as stack:
        inputs = []
        total = 0
        for index, source in enumerate(sources):
            fd = os.open(source, flags)
            stream = stack.enter_context(os.fdopen(fd, "rb"))
            info = os.fstat(stream.fileno())
            ceiling = MAX_APK if index == 0 else budget
            if not stat.S_ISREG(info.st_mode) or not 0 < info.st_size <= ceiling:
                raise ValueError("member raw size exceeds snapshot budget")
            total += info.st_size
            if total > MAX_ASSET_SET:
                raise ValueError("selected raw package set exceeds classic archive bound")
            inputs.append((stream, info.st_size))
        # Two bounded raw copies (private snapshot + stored wrapper), up to
        # base/native/converter scratch (1 GiB reserve), and 2 GiB free space.
        if shutil.disk_usage(directory).free < 2 * total + 1024**3 + 2 * 1024**3:
            raise ValueError("insufficient disk reserve for explicit signed asset set")
        for index, (stream, expected) in enumerate(inputs):
            with (directory / f"member-{index}.apk").open("xb") as out:
                remaining = expected
                while remaining:
                    chunk = stream.read(min(128 * 1024, remaining))
                    if not chunk:
                        raise ValueError("APK source truncated during snapshot")
                    out.write(chunk)
                    remaining -= len(chunk)
                if stream.read(1):
                    raise ValueError("APK source grew during snapshot")
                os.fchmod(out.fileno(), 0o400)

def surface_receipts(stage):
    root = Path(stage)
    raw = root / "native-frame"

    def bounded(path, limit):
        if not path.is_file() or path.is_symlink() or not 0 < path.stat().st_size <= limit:
            raise ValueError("missing or invalid native Surface receipt")
        return path.read_bytes()

    manifest_file = raw / "frames.txt"
    lines = bounded(manifest_file, 512).splitlines(keepends=True)
    if not 1 <= len(lines) <= 8:
        raise ValueError("native Surface frame count out of bounds")
    receipts = {"frames.txt": manifest_file, "canvas.commands": root / "frame.commands",
                "classes.txt": root / "classes.txt"}
    for index, line in enumerate(lines, 1):
        match = re.fullmatch(rb"([1-8]) ([1-9][0-9]{0,9}) ([1-9][0-9]{0,2}) ([1-9][0-9]{0,2})\n", line)
        if not match:
            raise ValueError("invalid native Surface frame receipt")
        sequence, generation, width, height = map(int, match.groups())
        if sequence != index or not (generation <= 2147483647 and width <= 128 and height <= 128):
            raise ValueError("native Surface sequence/geometry out of bounds")
        rgba_file = raw / f"frame-{index}.rgba"
        rgba = bounded(rgba_file, 128 * 128 * 4)
        if len(rgba) != width * height * 4:
            raise ValueError("native Surface pixel length disagrees with geometry")
        rgb = bytes(channel for i in range(0, len(rgba), 4) for channel in rgba[i:i+3])
        ppm_file = root / f"frame-{index}.ppm"
        ppm_file.write_bytes(f"P6\n{width} {height}\n255\n".encode("ascii") + rgb)
        receipts[rgba_file.name] = rgba_file
        receipts[ppm_file.name] = ppm_file

    # Retain the most recent real frame under the previous public filenames.
    geometry_file = raw / "surface.txt"
    rgba_file = raw / "frame.rgba"
    if (bounded(geometry_file, 64) != f"{generation} {width} {height}\n".encode("ascii")
            or bounded(rgba_file, 128 * 128 * 4) != rgba):
        raise ValueError("last Surface receipt disagrees with frame sequence")
    (root / "frame.ppm").write_bytes(ppm_file.read_bytes())
    receipts.update({"frame.ppm": root / "frame.ppm", "frame.rgba": rgba_file, "surface.txt": geometry_file})
    return receipts

def audio_receipt(stage):
    # Only the private trusted supervisor capture, not app-provided audio.
    path = Path(stage) / "native-audio.wav"
    if not path.is_file() or path.is_symlink() or not 44 < path.stat().st_size <= 44 + 512 * 1920:
        raise ValueError("native WAV receipt absent or out of bounds")
    data = path.read_bytes()
    riff, size, wave, fmt, fmt_len, tag, channels, rate, byte_rate, align, bits, marker, pcm_len = struct.unpack_from("<4sI4s4sIHHIIHH4sI", data)
    if (riff, wave, fmt, fmt_len, tag, channels, rate, byte_rate, align, bits, marker) != (
            b"RIFF", b"WAVE", b"fmt ", 16, 1, 2, 48000, 192000, 4, 16, b"data"):
        raise ValueError("unexpected native PCM WAV format")
    if size != len(data) - 8 or pcm_len != len(data) - 44 or pcm_len % 4:
        raise ValueError("native PCM WAV length mismatch")
    return path

def publish(stage, destination, surface=False, audio=False):
    target = Path(destination).absolute()
    # Only the newly owned sibling is ever removed. Rename atomically without
    # clobbering an existing output (even an empty directory or symlink).
    temporary = Path(tempfile.mkdtemp(prefix=".ddb-publish-", dir=target.parent))
    try:
        receipts = surface_receipts(stage) if surface else {
            name: Path(stage) / name for name in ("frame.ppm", "frame.commands", "classes.txt")
        }
        if audio:
            receipts["audio.wav"] = audio_receipt(stage)
        for name, receipt in receipts.items():
            with (temporary / name).open("xb") as out, receipt.open("rb") as src:
                shutil.copyfileobj(src, out)
                os.fchmod(out.fileno(), 0o600)
        rename = ctypes.CDLL(None, use_errno=True).renameat2
        rename.argtypes = (ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint)
        rename.restype = ctypes.c_int
        if rename(-100, os.fsencode(temporary), -100, os.fsencode(target), 1) != 0:
            number = ctypes.get_errno()
            raise OSError(number, os.strerror(number))
    finally:
        if temporary.exists():
            shutil.rmtree(temporary)

if __name__ == "__main__":
    try:
        operation, *args = sys.argv[1:]
        if operation == "snapshot":
            snapshot(*args)
        elif operation == "snapshot-set":
            snapshot_set(*args)
        elif operation == "publish":
            publish(*args)
        elif operation == "publish-surface":
            publish(*args, surface=True)
        elif operation == "publish-combined":
            publish(*args, surface=True, audio=True)
        elif operation == "publish-audio":
            publish(*args, audio=True)
        else:
            raise ValueError("unknown launch file operation")
    except (OSError, ValueError) as error:
        sys.exit("DDB launch files: " + str(error))
