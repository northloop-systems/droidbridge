"""Focused test of the trusted anonymous-pipe owner, with no APK or JNI claims."""

from pathlib import Path
import subprocess
import sys
import unittest


ASSET_RUN = Path(__file__).resolve().parents[1] / "run-with-signed-assets.py"

BROKER = r"""
import errno, os, sys
mode = sys.argv[1]
for fd in range(7, 32):
    try:
        os.fstat(fd)
    except OSError as error:
        assert error.errno == errno.EBADF
    else:
        raise AssertionError("unintended inherited file descriptor")
if mode == "no-ready":
    os.write(1, b"not ready\n")
    raise SystemExit(9)
os.write(1, b"DDB signed asset service ready\n")
for fd, expected in ((3, b"managed"), (5, b"native")):
    assert os.read(fd, len(expected)) == expected
    os.write(fd + 1, expected.upper())
assert not os.read(0, 1)
raise SystemExit(9 if mode == "close-fails" else 0)
"""

SUPERVISOR = r"""
import errno, os, sys
mode = sys.argv[1]
for fd in range(7, 32):
    try:
        os.fstat(fd)
    except OSError as error:
        assert error.errno == errno.EBADF
    else:
        raise AssertionError("unintended inherited file descriptor")
for fd, payload in ((3, b"managed"), (5, b"native")):
    os.write(fd, payload)
    assert os.read(fd + 1, len(payload)) == payload.upper()
os.write(1, b"x" * 8200 if mode == "over-limit" else b"owned frame\n")
raise SystemExit(7 if mode == "supervisor-fails" else 0)
"""


class AssetPipeOwnerTest(unittest.TestCase):
    def scenario(self, mode):
        return subprocess.run(
            [sys.executable, "-I", str(ASSET_RUN),
             "--broker", sys.executable, "-I", "-c", BROKER, mode,
             "--supervisor", sys.executable, "-I", "-c", SUPERVISOR, mode],
            capture_output=True,
            timeout=12,
        )

    def test_owned_channels_and_clean_finalization(self):
        result = self.scenario("ok")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, b"owned frame\n")

    def test_does_not_launch_before_readiness(self):
        result = self.scenario("no-ready")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(result.stdout)
        self.assertIn(b"did not become ready", result.stderr)

    def test_supervisor_negative_status_withholds_output(self):
        result = self.scenario("supervisor-fails")
        self.assertEqual(result.returncode, 7, result.stderr)
        self.assertFalse(result.stdout)

    def test_broker_negative_status_withholds_output(self):
        result = self.scenario("close-fails")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(result.stdout)
        self.assertIn(b"did not stop cleanly", result.stderr)

    def test_oversized_result_withholds_output(self):
        result = self.scenario("over-limit")
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(result.stdout)
        self.assertIn(b"exceeds protocol limit", result.stderr)


if __name__ == "__main__":
    unittest.main()
