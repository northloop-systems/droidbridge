"""Independent WAV oracle for original arithmetic test noise from the signed session."""
from hashlib import sha256
from pathlib import Path
import struct
import sys
import wave

path = Path(sys.argv[1])
expected = b"".join(
    struct.pack("<hh", (((i*73+k*101)%257)-128)*13, (((i*29+k*47)%251)-125)*11)
    for k in range(1,301) for i in range(480)
)
with wave.open(str(path), "rb") as wav:
    actual = wav.readframes(144001)
    if (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) != (2,2,48000,144000):
        raise SystemExit("Session WAV format does not match the authored PCM profile")
    if actual != expected:
        raise SystemExit("Session PCM sample bytes do not match the authored oracle")
if path.stat().st_size != 44 + len(expected):
    raise SystemExit("Session WAV has an unexpected size")
print("Session PCM: authored capture only, 144000 stereo PCM16 frames at 48 kHz:", sha256(actual).hexdigest())
print("Session WAV SHA-256:", sha256(path.read_bytes()).hexdigest())
