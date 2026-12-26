"""Bounded acquisition and no-clobber publication for the developer launcher."""
import ctypes
import os
import shutil
import stat
import sys
import tempfile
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

def publish(stage, destination):
    target = Path(destination).absolute()
    # Only the newly owned sibling is ever removed. Rename atomically without
    # clobbering an existing output (even an empty directory or symlink).
    temporary = Path(tempfile.mkdtemp(prefix=".ddb-publish-", dir=target.parent))
    try:
        for name in ("frame.ppm", "frame.commands", "classes.txt"):
            with (temporary / name).open("xb") as out, (Path(stage) / name).open("rb") as src:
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
        elif operation == "publish":
            publish(*args)
        else:
            raise ValueError("unknown launch file operation")
    except (OSError, ValueError) as error:
        sys.exit("DDB launch files: " + str(error))
