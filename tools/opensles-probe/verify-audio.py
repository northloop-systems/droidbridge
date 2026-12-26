"""Strictly verify bounded authored offline PCM and callback records; never play audio."""
from pathlib import Path
import hashlib
import struct
import sys
import wave

expected_len = 2 * 1920 + 5 * 20
with Path(sys.argv[1]).open("rb") as src:
    data = src.read(expected_len + 1)
assert len(data) == expected_len, "incomplete/oversized fixture receipt"
position = 0
pcm = bytearray()

def record(magic, tag, index, count, size):
    global position
    assert struct.unpack_from("<IIIII", data, position) == (magic, tag, index, count, size)
    position += 20
    payload = data[position:position + size]
    position += size
    assert len(payload) == size
    return payload

for index in (1, 2):
    payload = record(0x41554431, 1, index, 480, 1920)
    expected = b"".join(
        struct.pack("<hh", (((i*73+index*101)%257)-128)*13,
                    (((i*29+index*47)%251)-125)*11)
        for i in range(480)
    )
    assert payload == expected, "wrong PCM packet"
    pcm.extend(payload)
    record(0x54535431, 2, index, 2-index, 0)  # callback witnesses updated queue state
record(0x54535431, 3, 2, 0, 0)
assert position == len(data)
out = Path(sys.argv[2])
with wave.open(str(out), "rb") as wav:
    assert (wav.getnchannels(), wav.getsampwidth(), wav.getframerate(), wav.getnframes()) == (2,2,48000,960)
    assert wav.readframes(961) == pcm
print("960 stereo PCM16 frames at 48000 Hz (20 ms); two callbacks in FIFO order")
print("PCM SHA-256", hashlib.sha256(pcm).hexdigest())
print("WAV SHA-256", hashlib.sha256(out.read_bytes()).hexdigest())
