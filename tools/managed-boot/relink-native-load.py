"""Relink only Android System.loadLibrary references in translated app classes.

The signed APK and pinned translator are never edited. Class-file bytecode,
descriptors, stack maps and unrelated constant-pool entries are unchanged.
The trusted launcher supplies the checked target and verifies app ownership.
"""
from pathlib import Path
import struct
import re
import sys
import zipfile

MAX_JAR = 128 * 1024 * 1024
MAX_CLASS = 8 * 1024 * 1024
MAX_MEMBERS = 20000
SYSTEM = b"java/lang/System"
RUNTIME = b"java/lang/Runtime"
HOOK = b"ddb/runtime/NativeLoad"
STRING_VOID = b"(Ljava/lang/String;)V"


def fail(message):
    raise ValueError(message)


def relink(data):
    if len(data) < 10 or len(data) > MAX_CLASS or data[:4] != b"\xca\xfe\xba\xbe":
        fail("invalid translated class header")
    count = struct.unpack_from(">H", data, 8)[0]
    if count < 1:
        fail("invalid constant pool count")
    entries = [None] * count
    pos, index = 10, 1
    fixed = {3: 4, 4: 4, 5: 8, 6: 8, 7: 2, 8: 2, 9: 4, 10: 4,
             11: 4, 12: 4, 15: 3, 16: 2, 17: 4, 18: 4, 19: 2, 20: 2}
    while index < count:
        if pos >= len(data):
            fail("truncated constant pool")
        tag, offset = data[pos], pos + 1
        if tag == 1:
            if offset + 2 > len(data):
                fail("truncated constant UTF8")
            length = struct.unpack_from(">H", data, offset)[0]
            offset += 2
        else:
            length = fixed.get(tag)
            if length is None:
                fail("unsupported constant pool tag")
        pos = offset + length
        if pos > len(data):
            fail("truncated constant pool entry")
        entries[index] = (tag, offset, data[offset:pos])
        index += 2 if tag in (5, 6) else 1
        if index > count:
            fail("invalid wide constant pool entry")
    if pos + 6 > len(data):
        fail("truncated class body")
    pool_end = pos

    def entry(index, tag):
        if not 0 < index < count or entries[index] is None or entries[index][0] != tag:
            fail("invalid constant pool reference")
        return entries[index][2]

    def utf(index):
        return entry(index, 1)

    def owner(index):
        return utf(struct.unpack(">H", entry(index, 7))[0])

    selected = set()
    for index, value in enumerate(entries):
        if value is None or value[0] not in (10, 11):
            continue
        tag, _, payload = value
        class_index, name_type = struct.unpack(">HH", payload)
        class_name = owner(class_index)
        name_index, desc_index = struct.unpack(">HH", entry(name_type, 12))
        name, descriptor = utf(name_index), utf(desc_index)
        if class_name == HOOK and name == b"loadLibrary":
            fail("translated app directly references trusted native link target")
        if descriptor == STRING_VOID and (
            (class_name == SYSTEM and name == b"load") or
            (class_name == RUNTIME and name in (b"load", b"loadLibrary"))
        ):
            fail("unsupported native load API; only direct System.loadLibrary is admitted")
        if class_name == SYSTEM and name == b"loadLibrary" and descriptor == STRING_VOID:
            if tag != 10:
                fail("unsupported interface native load reference")
            selected.add(index)
    if not selected:
        return data, 0
    for value in entries:
        if value is not None and value[0] == 15:
            if struct.unpack_from(">H", value[2], 1)[0] in selected:
                fail("indirect System.loadLibrary method handles are unsupported")
    if count > 65533:
        fail("constant pool cannot admit native link target")
    # Append only a UTF8 and Class record, leaving all old indices intact.
    mutable = bytearray(data)
    for index in selected:
        struct.pack_into(">H", mutable, entries[index][1], count + 1)
    struct.pack_into(">H", mutable, 8, count + 2)
    extra = b"\x01" + struct.pack(">H", len(HOOK)) + HOOK + b"\x07" + struct.pack(">H", count)
    return bytes(mutable[:pool_end]) + extra + bytes(mutable[pool_end:]), len(selected)


def relink_jar(source, destination, member_budget=MAX_MEMBERS):
    if source.stat().st_size > MAX_JAR or destination.exists() or destination.is_symlink():
        fail("translated jar input/output bounds")
    changed = 0
    with zipfile.ZipFile(source) as original:
        members = original.infolist()
        names = [member.filename for member in members]
        if (len(names) > member_budget or len(names) != len(set(names))
                or sum(member.file_size for member in members) > MAX_JAR):
            fail("translated jar member budget")
        # Allocate a fresh destination exclusively. The launch staging owner
        # removes the whole temporary directory if any check fails.
        with zipfile.ZipFile(destination, "x", compression=zipfile.ZIP_DEFLATED) as output:
            for member in members:
                if member.filename.endswith(".class"):
                    if member.file_size > MAX_CLASS:
                        fail("translated class exceeds budget")
                    data, references = relink(original.read(member))
                    changed += references
                else:
                    data = original.read(member)
                output.writestr(member, data)
            if changed == 0:
                fail("admitted app has no direct System.loadLibrary reference")
    print("DDB native-load compatibility link: " + str(changed) + " exact translated method reference(s)")


def main():
    args = sys.argv[1:]
    member_budget = MAX_MEMBERS
    if args and args[0].startswith("--class-budget="):
        value = args.pop(0).split("=", 1)[1]
        if not re.fullmatch(r"[1-9][0-9]{4}", value) or not MAX_MEMBERS < int(value) <= 50000:
            fail("invalid native relink class budget")
        member_budget = int(value) + 128
    if len(args) != 2:
        fail("usage: relink-native-load.py [--class-budget=N] TRANSLATED_JAR NEW_LINKED_JAR")
    relink_jar(Path(args[0]), Path(args[1]), member_budget)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, struct.error, IndexError, zipfile.BadZipFile) as error:
        sys.exit("DDB native-load link refused: " + str(error))
