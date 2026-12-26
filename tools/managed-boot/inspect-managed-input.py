"""Preflight signed developer APKs and require faithful DEX-to-JVM class inventory."""
import re
import struct
import sys
import zipfile
from pathlib import Path

MAX_APK = 128 * 1024 * 1024
MAX_CLASSES = 20000
DEX_NAME = re.compile(r"classes(?:[2-9]|[1-9][0-9]+)?\.dex\Z")
RESERVED = ("java/", "javax/", "jdk/", "sun/", "com/sun/", "android/", "ddb/")

def fail(message):
    raise ValueError(message)

def dex_classes(data, declarations, native):
    if len(data) < 112 or not re.fullmatch(rb"dex\n0[0-9]{2}\x00", data[:8]):
        fail("unsupported DEX header")
    def u32(offset):
        return struct.unpack_from("<I", data, offset)[0]
    if u32(32) != len(data) or u32(36) != 112 or u32(40) != 0x12345678:
        fail("invalid DEX header bounds")
    strings, strings_off, types, types_off = (u32(i) for i in (56, 60, 64, 68))
    count, table = u32(96), u32(100)
    protos, proto_off, method_count, method_off = (u32(i) for i in (72, 76, 88, 92))
    if count > MAX_CLASSES or table + count * 32 > len(data):
        fail("DEX class table exceeds budget")
    def uleb(offset):
        result = 0
        for shift in range(0, 35, 7):
            value = data[offset]
            offset += 1
            result |= (value & 127) << shift
            if value < 128:
                return result, offset
        fail("malformed DEX ULEB128")
    def string(index):
        if index >= strings:
            fail("DEX string index out of bounds")
        _, offset = uleb(u32(strings_off + 4 * index))
        end = data.find(b"\0", offset, offset + 1024)
        if end < 0:
            fail("invalid DEX string")
        return data[offset:end].decode("ascii")

    def typename(index):
        if index >= types:
            fail("DEX type index out of bounds")
        return string(u32(types_off + 4 * index))

    def method(index):
        if index >= method_count:
            fail("DEX method index out of bounds")
        owner, proto, name = struct.unpack_from("<HHI", data, method_off + 8 * index)
        if proto >= protos:
            fail("DEX prototype index out of bounds")
        _, returns, parameters = struct.unpack_from("<III", data, proto_off + 12 * proto)
        args = []
        if parameters:
            size = u32(parameters)
            if size > 255:
                fail("DEX method argument budget")
            args = [typename(struct.unpack_from("<H", data, parameters + 4 + 2 * i)[0]) for i in range(size)]
        return typename(owner) + "->" + string(name) + "(" + "".join(args) + ")" + typename(returns)

    for i in range(count):
        entry = table + 32 * i
        descriptor = typename(u32(entry))
        if not re.fullmatch(r"L(?:[A-Za-z0-9_$]+/)*[A-Za-z0-9_$]+;", descriptor):
            fail("unsupported DEX class descriptor: " + descriptor)
        name = descriptor[1:-1]
        if name.startswith(RESERVED):
            fail("reserved runtime class: " + descriptor)
        body = u32(entry + 24)
        if body:
            sizes = []
            for _ in range(4):
                size, body = uleb(body)
                sizes.append(size)
            if sum(sizes) > 100000:
                fail("DEX class data exceeds budget")
            for _ in range(sizes[0] + sizes[1]):
                _, body = uleb(body)
                _, body = uleb(body)
            for methods in sizes[2:]:
                idx = 0
                for _ in range(methods):
                    delta, body = uleb(body)
                    flags, body = uleb(body)
                    _, body = uleb(body)
                    idx += delta
                    if flags & 0x100:
                        declaration = method(idx)
                        if not native:
                            fail("unsupported native method " + declaration + "; native admission required")
                        owner, name_sig = declaration.split("->", 1)
                        method_name, sig = name_sig.split("(", 1)
                        signature = "(" + sig
                        if owner != descriptor or not flags & 8 or signature not in ("()I", "(I)I", "()V") or not re.fullmatch(r"[A-Za-z_$][A-Za-z0-9_$]{0,63}", method_name):
                            fail("unsupported installed native declaration " + declaration)
                        if any(d[0] != owner or d[1] == method_name or d[2] == signature for d in declarations):
                            fail("ambiguous installed native declaration " + declaration)
                        declarations.append((owner, method_name, signature))
        yield name + ".class"

def scan(paths, native=None):
    result = set()
    declarations = []
    found_native = False
    for i, path in enumerate(paths):
        with zipfile.ZipFile(path) as archive:
            members = archive.infolist()
            names = [m.filename for m in members]
            if len(names) != len(set(names)) or len(names) > 10000 or sum(m.file_size for m in members) > MAX_APK:
                fail("duplicate or excessive package entries")
            if "AndroidManifest.xml" not in names:
                fail("manifest missing")
            for member in members:
                name = member.filename
                if name.startswith("lib/") and not member.is_dir():
                    if not native or i or found_native or name != "lib/arm64-v8a/" + native:
                        fail("unsupported native ELF entry " + name + "; native admission required")
                    found_native = True
                if name.endswith(".class"):
                    fail("APK contains host JVM classes")
                if name.endswith(".dex"):
                    if i or not DEX_NAME.fullmatch(name):
                        fail("unsupported non-base DEX: " + name)
                    for clazz in dex_classes(archive.read(member), declarations, native):
                        if clazz in result or len(result) >= MAX_CLASSES:
                            fail("duplicate or excessive DEX classes")
                        result.add(clazz)
                if i and name.startswith("res/") and not member.is_dir():
                    fail("split resources unsupported: " + name)
    if not result:
        fail("base has no managed DEX classes")
    if native and (not found_native or not declarations):
        fail("explicit installed native mode requires selected ARM64 ELF and supported native declarations")
    return result, declarations

def main():
    command, inventory, *paths = sys.argv[1:]
    if command == "apk":
        classes, _ = scan(paths)
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
    elif command == "apk-native":
        basename, owner_out, *paths = paths
        classes, declarations = scan(paths, basename)
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
        Path(owner_out).write_text(declarations[0][0][1:-1].replace("/", ".") + "\n")
    elif command == "jar":
        expected = Path(inventory).read_text().splitlines()
        with zipfile.ZipFile(paths[0]) as archive:
            actual = [x for x in archive.namelist() if x.endswith(".class")]
            if sorted(actual) != expected:
                fail("DEX translation did not preserve exact class inventory")
    else:
        fail("unknown inspection mode")

if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, struct.error, IndexError, zipfile.BadZipFile) as error:
        sys.exit("DDB managed admission: " + str(error))
