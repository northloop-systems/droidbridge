"""Build intentionally malformed synthetic DEX metadata with aliased class data.

Nothing is signed or launched. It tests only the opt-in aggregate parse bound,
without acquiring, disassembling, or running any application.
"""
import struct
import sys
from zipfile import ZipFile
from pathlib import Path

count = 21
strings = 112
types = strings + count * 4
classes = types + count * 4
data = bytearray(classes + count * 32)
data[:8] = b"dex\n035\0"
pack = lambda offset, value: struct.pack_into("<I", data, offset, value)
pack(36, 112)
pack(40, 0x12345678)
pack(56, count)
pack(60, strings)
pack(64, count)
pack(68, types)
pack(96, count)
pack(100, classes)
for index in range(count):
    descriptor = f"Ldev/authored/C{index:02d};".encode("ascii")
    pack(strings + index * 4, len(data))
    pack(types + index * 4, index)
    pack(classes + index * 32, index)
    data.extend(bytes([len(descriptor)]) + descriptor + b"\0")
body_offset = len(data)
# ULEB128 100,000 static fields, the three other counts are zero.
data.extend(b"\xa0\x8d\x06\0\0\0" + b"\0\0" * 100_000)
for index in range(count):
    pack(classes + index * 32 + 24, body_offset)
pack(32, len(data))
with ZipFile(Path(sys.argv[1]), "x") as archive:
    archive.writestr("AndroidManifest.xml", b"authored synthetic preflight only")
    archive.writestr("classes.dex", data)
