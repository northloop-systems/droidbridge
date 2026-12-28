"""Small synthetic DEX and ZIP inputs for the installed APK scanner."""
import runpy
import struct
import tempfile
import unittest
import zipfile
from pathlib import Path

scanner = runpy.run_path(str(Path(__file__).resolve().parents[1] / "inspect-managed-input.py"))


def dex(name):
    descriptor = f"L{name};".encode("ascii")
    data = bytearray(152) + bytes([len(descriptor)]) + descriptor + b"\0"
    data[:8] = b"dex\n035\0"
    struct.pack_into("<III", data, 32, len(data), 112, 0x12345678)
    struct.pack_into("<IIII", data, 56, 1, 112, 1, 116)
    struct.pack_into("<II", data, 96, 1, 120)
    struct.pack_into("<I", data, 112, 152)
    return data


class InstalledPreflight(unittest.TestCase):
    def test_bundled_classes(self):
        for name in ("android/support/customtabs/Callback$_Parcel", "androidx/core/package-info",
                     "example/auth-api-phone/Entry", "javax/annotation/concurrent/GuardedBy",
                     "javax/inject/Inject"):
            self.assertEqual(list(scanner["dex_classes"](dex(name), [], False)), [name + ".class"])

    def test_platform_and_paths_stay_reserved(self):
        for name in ("android/app/Activity", "android/supportX/Fake", "android/support/../app/Fake",
                     "javax/annotation/processing/Processor", "javax/crypto/Cipher", "ddb/runtime/NativeLoad"):
            with self.assertRaises(ValueError):
                list(scanner["dex_classes"](dex(name), [], False))

    def test_signing_metadata_does_not_admit_other_payloads(self):
        with tempfile.TemporaryDirectory() as tmp:
            with zipfile.ZipFile(Path(tmp) / "split.apk", "w") as archive:
                for name in ("AndroidManifest.xml", "assets/data", "META-INF/MANIFEST.MF",
                             "META-INF/BNDLTOOL.SF", "META-INF/BNDLTOOL.RSA", "stamp-cert-sha256"):
                    archive.writestr(name, bytes(32))
                extent = scanner["asset_only_extent"]
                self.assertEqual(extent(archive, archive.infolist()), 192)
                archive.writestr("META-INF/other.dex", b"bad")
                self.assertEqual(extent(archive, archive.infolist()), 0)


if __name__ == "__main__":
    unittest.main()
