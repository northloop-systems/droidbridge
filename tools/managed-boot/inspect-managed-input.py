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
GENERAL_EXTRA = frozenset(("(Ljava/lang/String;)V", "(ILjava/lang/String;J)V", "(II)V",
                           "(JJ)V", "(JJZ)V", "(Ljava/lang/Object;)V", "([B)V", "([I)V", "()[B", "()[I", "([B)[B", "([I)[I", "()Ljava/lang/String;", "(Ljava/lang/String;)Ljava/lang/String;"))

def fail(message):
    raise ValueError(message)

def dex_classes(data, declarations, native, general=False, surface=False, native_assets=False):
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
                        if owner != descriptor or not re.fullmatch(r"[A-Za-z_$][A-Za-z0-9_$]{0,63}", method_name):
                            fail("unsupported installed native declaration " + declaration)
                        staticness = "S" if flags & 8 else "I"
                        if general:
                            if not re.fullmatch(r"\([IJZ]?\)[VIJZ]", signature) and signature not in GENERAL_EXTRA and not (surface and signature == "(Landroid/view/Surface;)I") and not (native_assets and signature == "(Landroid/content/res/AssetManager;)I"):
                                fail("unsupported installed JNI descriptor " + declaration)
                            if any(d[:3] == (owner, method_name, signature) for d in declarations):
                                fail("duplicate installed native declaration " + declaration)
                            if len(declarations) >= 128 or len({d[0] for d in declarations} | {owner}) > 32:
                                fail("installed primitive JNI declaration budget")
                        else:
                            if staticness != "S" or signature not in ("()I", "(I)I", "()V"):
                                fail("unsupported installed native declaration " + declaration)
                            if any(d[0] != owner or d[1] == method_name or d[2] == signature for d in declarations):
                                fail("ambiguous installed native declaration " + declaration)
                        declarations.append((owner, method_name, signature, staticness))
        yield name + ".class"

def scan(paths, native=None, general=False, dependencies=False, surface=False, native_assets=False):
    result = set()
    declarations = []
    found_native = False
    modules = set()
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
                    if not native:
                        fail("unsupported native ELF entry " + name + "; native admission required")
                    if not re.fullmatch(r"lib/arm64-v8a/lib[A-Za-z0-9_+.-]{1,96}\.so", name) or ".." in name or name in modules or len(modules) >= 32:
                        fail("invalid or duplicate installed ARM64 module " + name)
                    is_entry = name == "lib/arm64-v8a/" + native
                    if (is_entry and i != 0) or (not dependencies and (i or found_native or not is_entry)):
                        fail("unsupported native ELF entry " + name + "; explicit dependency profile required")
                    modules.add(name)
                    found_native = found_native or is_entry
                if name.endswith(".class"):
                    fail("APK contains host JVM classes")
                if name.endswith(".dex"):
                    if i or not DEX_NAME.fullmatch(name):
                        fail("unsupported non-base DEX: " + name)
                    for clazz in dex_classes(archive.read(member), declarations, native, general, surface, native_assets):
                        if clazz in result or len(result) >= MAX_CLASSES:
                            fail("duplicate or excessive DEX classes")
                        result.add(clazz)
                if i and name.startswith("res/") and not member.is_dir():
                    fail("split resources unsupported: " + name)
    if not result:
        fail("base has no managed DEX classes")
    if native_assets and not any(d[2] == "(Landroid/content/res/AssetManager;)I" for d in declarations):
        fail("installed native-assets profile requires exact AssetManager JNI declaration")
    if surface and not any(d[2] == "(Landroid/view/Surface;)I" for d in declarations):
        fail("installed Surface profile requires the exact Android Surface JNI declaration")
    if native and (not found_native or not declarations):
        fail("explicit installed native mode requires selected ARM64 ELF and supported native declarations")
    return result, declarations

def main():
    command, inventory, *paths = sys.argv[1:]
    if command == "apk":
        classes, _ = scan(paths)
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
    elif command in ("apk-native", "apk-general", "apk-surface", "apk-assets", "apk-combined"):
        basename, owner_out, dependency_mode, *paths = paths
        if dependency_mode not in ("single", "dependencies"):
            fail("unknown native dependency preflight mode")
        classes, declarations = scan(paths, basename, command != "apk-native", dependency_mode == "dependencies", command in ("apk-surface", "apk-combined"), command in ("apk-assets", "apk-combined"))
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
        if command != "apk-native":
            lines = ["\t".join((owner[1:-1], name, desc, mode)) for owner, name, desc, mode in declarations]
            Path(owner_out).write_text("\n".join(sorted(lines)) + "\n")
        else:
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
