"""Top-down RGBA8 oracle for the signed application's indexed rectangle."""
from hashlib import sha256
from pathlib import Path
import sys

# NDC bounds [-.75, .5] x [-.5, .75] map to pixel edges 4..24 and 3..18.
# Red rises from 10 to 210 over 20 pixels. Sample at each pixel center.
def color(x, y):
    if 4 <= x < 24 and 3 <= y < 18:
        return (15 + 10 * (x - 4), 64, 32, 255)
    return (17, 34, 51, 255)


expected = bytes(c for y in range(24) for x in range(32) for c in color(x, y))
with Path(sys.argv[1]).open("rb") as src:
    observed = src.read(len(expected) + 1)
if observed != expected:
    raise SystemExit("GLES indexed rectangle failed the exact pixel-center oracle")
print(f"GLES3 indexed rectangle passed all 768 pixels, SHA-256 {sha256(observed).hexdigest()}")
