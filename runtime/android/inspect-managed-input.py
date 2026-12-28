"""Preflight signed developer APKs and require faithful DEX-to-JVM class inventory."""
import re
import struct
import stat
import sys
import zipfile
from pathlib import Path

MAX_APK = 128 * 1024 * 1024
MAX_ASSET_SET = 1792 * 1024 * 1024
MAX_CLASSES = 20000
MAX_MANAGED_CLASSES = 50000
MAX_LARGE_CLASS_DATA = 2_000_000
DEX_NAME = re.compile(r"classes(?:[2-9]|[1-9][0-9]+)?\.dex\Z")
RESERVED = ("java/", "javax/", "jdk/", "sun/", "com/sun/", "android/", "ddb/")
GENERAL_EXTRA = frozenset(("(Ljava/lang/String;)V", "(Ljava/lang/String;)Z", "(ILjava/lang/String;J)V", "(II)V",
                           "(IIII)V", "(JJJJ)V",
                           "(JLjava/lang/Class;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;",
                           "(JJ)V", "(JJZ)V", "(Ljava/lang/Object;)V", "([B)V", "([I)V", "()[B", "()[I", "([B)[B", "([I)[I", "()Ljava/lang/String;", "(Ljava/lang/String;)Ljava/lang/String;", "(JJJLjava/lang/String;)V", "(JJLjava/lang/String;)V", "(ILjava/lang/String;Ljava/lang/String;J)V"))

SURFACE_DESCRIPTORS = frozenset(("(Landroid/view/Surface;)I", "(Landroid/view/Surface;)V", "(ILandroid/view/Surface;)V", "(ILandroid/view/Surface;)Z"))
APP_REFERENCE_DESCRIPTOR = re.compile(r"\(L([A-Za-z_$][A-Za-z0-9_$]*(?:/[A-Za-z_$][A-Za-z0-9_$]*)+);\)[VZ]\Z")


def app_reference_class(signature):
    match = APP_REFERENCE_DESCRIPTOR.fullmatch(signature)
    if match and len(match[1]) <= 240 and not match[1].startswith(RESERVED):
        return match[1]
    return None


ASSET_DESCRIPTORS = frozenset(("(Landroid/content/res/AssetManager;)I", "(Landroid/content/res/AssetManager;)V"))

def fail(message):
    raise ValueError(message)

def dex_classes(data, declarations, native, general=False, surface=False, native_assets=False, class_budget=MAX_CLASSES, class_work=None):
    if len(data) < 112 or not re.fullmatch(rb"dex\n0[0-9]{2}\x00", data[:8]):
        fail("unsupported DEX header")
    def u32(offset):
        return struct.unpack_from("<I", data, offset)[0]
    if u32(32) != len(data) or u32(36) != 112 or u32(40) != 0x12345678:
        fail("invalid DEX header bounds")
    strings, strings_off, types, types_off = (u32(i) for i in (56, 60, 64, 68))
    count, table = u32(96), u32(100)
    protos, proto_off, method_count, method_off = (u32(i) for i in (72, 76, 88, 92))
    if count > class_budget or table + count * 32 > len(data):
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
        # DEX binary names can contain hyphens, including package-info and
        # generated library packages that are not Java source identifiers.
        if not re.fullmatch(r"L(?:[A-Za-z0-9_$-]+/)*[A-Za-z0-9_$-]+;", descriptor):
            fail("unsupported DEX class descriptor: " + descriptor)
        name = descriptor[1:-1]
        # These libraries ship in the APK. Keep JDK subpackages such as
        # javax/annotation/processing reserved.
        bundled = (name.startswith("android/support/") or
                   name.rpartition("/")[0] in ("javax/annotation", "javax/annotation/meta",
                                               "javax/annotation/concurrent", "javax/inject"))
        if name.startswith(RESERVED) and not bundled:
            fail("reserved runtime class: " + descriptor)
        body = u32(entry + 24)
        if body:
            sizes = []
            for _ in range(4):
                size, body = uleb(body)
                sizes.append(size)
            members = sum(sizes)
            if members > 100000:
                fail("DEX class data exceeds budget")
            if class_work is not None:
                # Each encoded field/method counts even if class_data offsets
                # alias. This is a total parse-work cap across all DEX files.
                if members > class_work[0]:
                    fail("managed DEX class-data work budget exceeded")
                class_work[0] -= members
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

# Untrusted preflight only. The native stager and signed broker independently
# classify the exact same signed member through the bounded Rust archive reader.
def asset_only_extent(archive, members):
    expanded = 0
    assets = False
    for member in members:
        name = member.filename
        parts = name.rstrip("/").split("/")
        kind = stat.S_IFMT(member.external_attr >> 16)
        if (len(name.encode("utf-8")) > 1024 or any(part in ("", ".", "..") for part in parts)
                or any(ord(ch) < 32 or ord(ch) == 127 or ch in ("\\", ":") for ch in name)
                or kind not in (0, stat.S_IFDIR if member.is_dir() else stat.S_IFREG)
                or (member.is_dir() and member.file_size != 0)):
            return 0
        expanded += member.file_size
        if expanded > MAX_ASSET_SET:
            return 0
        if name == "AndroidManifest.xml" and not member.is_dir() and 0 < member.file_size <= 1024**2:
            continue
        if name == "resources.arsc" and not member.is_dir() and member.file_size == 40:
            if archive.read(member).hex() == "02000c00280000000000000001001c001c0000000000000000000000000100001c00000000000000":
                continue
            return 0
        if not member.is_dir() and name in ("META-INF/MANIFEST.MF", "META-INF/BNDLTOOL.SF",
                                            "META-INF/BNDLTOOL.RSA", "stamp-cert-sha256"):
            if not 0 < member.file_size <= (32 if name == "stamp-cert-sha256" else 1024**2):
                return 0
            continue
        limit = 2 * MAX_APK if member.compress_type == zipfile.ZIP_STORED else MAX_APK
        if (not name.startswith("assets/") or member.file_size > limit
                or name.rstrip("/").lower().endswith((".so", ".dex", ".class", ".apk", ".jar"))):
            return 0
        assets |= not member.is_dir()
    return expanded if assets else 0

def scan(paths, native=None, general=False, dependencies=False, surface=False, native_assets=False, class_budget=MAX_CLASSES, asset_budget=0):
    result = set()
    declarations = []
    class_work = [MAX_LARGE_CLASS_DATA] if class_budget != MAX_CLASSES else None
    found_native = False
    modules = set()
    asset_raw = asset_expanded = 0
    for i, path in enumerate(paths):
        with zipfile.ZipFile(path) as archive:
            members = archive.infolist()
            names = [m.filename for m in members]
            if len(names) != len(set(names)) or len(names) > 10000:
                fail("duplicate or excessive package entries")
            expanded = asset_only_extent(archive, members) if i and asset_budget else 0
            raw = Path(path).stat().st_size
            if expanded:
                asset_raw += raw
                asset_expanded += expanded
                if max(asset_raw, asset_expanded) > asset_budget:
                    fail("asset-only split aggregate exceeds explicit budget")
            elif raw > MAX_APK or sum(m.file_size for m in members) > MAX_APK:
                fail("duplicate or excessive package entries; only explicit asset-only splits may exceed the bound")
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
                    if not dependencies and (i or found_native or not is_entry):
                        fail("unsupported native ELF entry " + name + "; explicit dependency profile required")
                    modules.add(name)
                    found_native = found_native or is_entry
                if name.endswith(".class"):
                    fail("APK contains host JVM classes")
                if name.endswith(".dex"):
                    if i or not DEX_NAME.fullmatch(name):
                        fail("unsupported non-base DEX: " + name)
                    for clazz in dex_classes(archive.read(member), declarations, native, general, surface, native_assets, class_budget, class_work):
                        if clazz in result or len(result) >= class_budget:
                            fail("duplicate or excessive DEX classes")
                        result.add(clazz)
                if i and name.startswith("res/") and not member.is_dir():
                    fail("split resources unsupported: " + name)
    if not result:
        fail("base has no managed DEX classes")
    if general:
        for owner, method, sig, _ in declarations:
            print("JNI inventory", owner, method, sig)
        unsupported = [owner + "->" + method + sig for owner, method, sig, _ in declarations
                       if not (re.fullmatch(r"\([IJZ]?\)[VIJZ]", sig) or sig in GENERAL_EXTRA
                               or sig == "(Landroid/content/Context;)V"
                               or (class_budget == MAX_CLASSES and app_reference_class(sig))
                               or (surface and sig in SURFACE_DESCRIPTORS)
                               or (native_assets and sig in ASSET_DESCRIPTORS))]
        if unsupported:
            print(f"Diagnostic only: leaving unsupported JNI methods unbound starting with {unsupported[0]} "
                 f"({len(unsupported)} unsupported of {len(declarations)} native methods, "
                 f"{len(result)} classes)")
            declarations = [d for d in declarations if d[0] + "->" + d[1] + d[2] not in unsupported]
        owners = {owner[1:-1] for owner, _, _, _ in declarations}
        reference_types = {app_reference_class(sig) for _, _, sig, _ in declarations} - {None}
        if len(owners | reference_types) > 32:
            fail("installed JNI owner/reference class budget")
        if any(name + ".class" not in result for name in reference_types):
            fail("installed JNI reference parameter must name an admitted DEX class")
    if native_assets and not any(d[2] in ASSET_DESCRIPTORS for d in declarations):
        print("Diagnostic only: no exact AssetManager JNI declaration")
    if surface and not any(d[2] in SURFACE_DESCRIPTORS for d in declarations):
        fail("installed Surface profile requires the exact Android Surface JNI declaration")
    if native and (not found_native or not declarations):
        fail("explicit installed native mode requires selected ARM64 ELF and supported native declarations")
    return result, declarations

def main():
    args = sys.argv[1:]
    class_budget = MAX_CLASSES
    native_class_budget = False
    asset_budget = 0
    while args and args[0].startswith(("--class-budget=", "--native-class-budget=", "--asset-split-budget=")):
        option = args.pop(0)
        value = option.split("=", 1)[1]
        if option.startswith("--asset-split-budget="):
            if asset_budget or not re.fullmatch(r"[1-9][0-9]{0,9}", value):
                fail("invalid or duplicate asset-only split budget")
            asset_budget = int(value)
            if not MAX_APK < asset_budget <= MAX_ASSET_SET:
                fail("asset-only split budget outside bounds")
        else:
            if class_budget != MAX_CLASSES or not re.fullmatch(r"[1-9][0-9]{4}", value) or not MAX_CLASSES < int(value) <= MAX_MANAGED_CLASSES:
                fail("invalid or duplicate managed class budget")
            class_budget = int(value)
            native_class_budget = option.startswith("--native-class-budget=")
    command, inventory, *paths = args
    if native_class_budget and command not in ("apk-general", "apk-combined", "jar"):
        fail("larger native class budget requires general scalar or combined admission")
    if not native_class_budget and class_budget != MAX_CLASSES and command not in ("apk", "jar"):
        fail("larger class budget is managed-only")
    if command == "apk":
        classes, _ = scan(paths, class_budget=class_budget, asset_budget=asset_budget)
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
    elif command in ("apk-native", "apk-general", "apk-surface", "apk-assets", "apk-combined", "apk-callbacks"):
        basename, owner_out, dependency_mode, *paths = paths
        if dependency_mode not in ("single", "dependencies"):
            fail("unknown native dependency preflight mode")
        classes, declarations = scan(paths, basename, command != "apk-native", dependency_mode == "dependencies", command in ("apk-surface", "apk-combined"), command in ("apk-assets", "apk-combined"), class_budget, asset_budget)
        if command == "apk-callbacks" and any(not re.fullmatch(r"\([IJZ]?\)[VIJZ]", d[2]) and d[2] not in ("(II)V", "(JJ)V", "(JJZ)V") for d in declarations):
            fail("Java callback profile requires admitted primitive native declarations")
        Path(inventory).write_text("\n".join(sorted(classes)) + "\n")
        if command != "apk-native":
            lines = ["\t".join((owner[1:-1], name, desc, mode)) for owner, name, desc, mode in declarations
                     if owner == "Lcom/unity3d/player/NativeLoader;" or
                     (owner, name, desc) in {("Lcom/unity3d/player/Camera2Wrapper;", "initCamera2Jni", "()V"),
                                             ("Lcom/unity3d/player/Camera2Wrapper;", "deinitCamera2Jni", "()V"),
                                             ("Lcom/unity3d/player/HFPStatus;", "deinitHFPStatusJni", "()V"),
                                             ("Lcom/unity3d/player/HFPStatus;", "initHFPStatusJni", "()V")} or
                     (owner, name, desc) == ("Lcom/unity3d/player/OrientationLockListener;", "nativeUpdateOrientationLockState", "(I)V") or
                     (owner == "Lcom/unity3d/player/UnityPlayer;" and (name,desc) in {("nativeFocusChanged","(Z)V"),("nativeResume","()V"),("nativeSendSurfaceChangedEvent","()V"),("nativeGetNoWindowMode","()Z"),("nativeRender","()Z")}) or
                     (owner, name, desc) == ("Lcom/unity3d/player/UnityPlayer;", "nativeRecreateGfxState", "(ILandroid/view/Surface;)V") or
                     (owner, name, desc) == ("Lcom/unity3d/player/UnityPlayer;", "initJni", "(Landroid/content/Context;)V")]
            Path(owner_out).write_text("\n".join(sorted(lines)) + "\n")
        else:
            Path(owner_out).write_text(declarations[0][0][1:-1].replace("/", ".") + "\n")
    elif command == "jar":
        inventory_path = Path(inventory)
        if inventory_path.stat().st_size > class_budget * 1024:
            fail("class inventory exceeds byte budget")
        expected = inventory_path.read_text().splitlines()
        if len(expected) > class_budget:
            fail("class inventory exceeds admitted class budget")
        with zipfile.ZipFile(paths[0]) as archive:
            if class_budget != MAX_CLASSES and (len(archive.infolist()) > class_budget + 128
                    or sum(item.file_size for item in archive.infolist()) > MAX_APK):
                fail("translated JAR exceeds managed output budget")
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
