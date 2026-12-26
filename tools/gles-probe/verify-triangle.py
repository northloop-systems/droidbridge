"""Independent pixel-center oracle for the authored 32x24 test surface."""
from hashlib import sha256
from pathlib import Path
import sys

width, height = 32, 24
triangle = ((-.65, -.62), (.65, -.62), (0., .68))
inside, outside = (208, 64, 32, 255), (17, 34, 51, 255)
edges = tuple(zip(triangle, (*triangle[1:], triangle[0])))

def color(x, y):
    px, py = 2 * (x + .5) / width - 1, 2 * (height - y - .5) / height - 1
    if all((bx - ax) * (py - ay) > (by - ay) * (px - ax)
           for (ax, ay), (bx, by) in edges):
        return inside
    return outside

pixels = [color(x, y) for y in range(height) for x in range(width)]
expected = bytes(channel for pixel in pixels for channel in pixel)
with Path(sys.argv[1]).open("rb") as src:
    observed = src.read(len(expected) + 1)
if observed != expected or pixels.count(inside) != 150:
    raise SystemExit("GLES triangle did not match the independent exact pixel-center oracle")
print(f"Actual GLES3 triangle: 150 shaded pixels, all {width * height} correct; SHA-256 {sha256(observed).hexdigest()}")
