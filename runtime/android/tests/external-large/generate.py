"""Add many tiny, independently authored valid JVM class definitions."""
import struct
import sys
from zipfile import ZipFile, ZIP_DEFLATED

def classfile(name):
    def utf8(text):
        data = text.encode("ascii")
        return b"\x01" + struct.pack(">H", len(data)) + data
    # A legal public JVM class with no fields or methods. Nothing executes
    # when this is loaded; its class identity is asserted by the Activity.
    return (bytes.fromhex("cafebabe00000034") + struct.pack(">H", 5)
            + utf8(name) + b"\x07\x00\x01" + utf8("java/lang/Object") + b"\x07\x00\x03"
            + struct.pack(">7H", 0x21, 2, 4, 0, 0, 0, 0))

with ZipFile(sys.argv[1], "a", compression=ZIP_DEFLATED) as jar:
    for index in range(int(sys.argv[2]), int(sys.argv[3])):
        name = f"org/northloop/external/generated/C{index:05d}"
        jar.writestr(name + ".class", classfile(name))
