"""Independently validate real session frames against exact pixel-center geometry."""
from fractions import Fraction as F
from hashlib import sha256
from pathlib import Path
import sys

root = Path(sys.argv[1])
expectations = (
    (32, 24, F(0), F(0)),
    (32, 24, F(-1, 4), F(0)),
    (32, 24, F(1, 4), F(1, 8)),
    (40, 30, F(1, 4), F(1, 8)),
)
shapes = ((F(-65, 100), F(-62, 100)), (F(65, 100), F(-62, 100)), (F(0), F(68, 100)))
inside, outside = (208, 64, 32, 255), (17, 34, 51, 255)
seen = set()
for index, (width, height, tx, ty) in enumerate(expectations, 1):
    points = tuple((x + tx, y + ty) for x,y in shapes)
    edges = tuple(zip(points, (*points[1:], points[0])))
    def color(x, y):
        px, py = F(2*x+1, width) - 1, 1 - F(2*y+1, height)
        winding = tuple((bx-ax)*(py-ay) - (by-ay)*(px-ax) for (ax,ay),(bx,by) in edges)
        if all(v >= 0 for v in winding) and 0 in winding:
            raise ValueError(f"fixture pixel tie in frame {index}")
        return inside if min(winding) > 0 else outside
    expected = bytes(c for y in range(height) for x in range(width) for c in color(x,y))
    with (root/f"frame-{index}.rgba").open("rb") as f:
        observed = f.read(len(expected)+1)
    if observed != expected:
        raise SystemExit(f"session frame {index} does not match independent geometry oracle")
    digest = sha256(observed).hexdigest()
    if digest in seen:
        raise SystemExit("interaction produced duplicate frames")
    seen.add(digest)
    print(f"Session frame {index}: all {width}x{height} pixels match; SHA-256 {digest}")
if sorted(p.name for p in root.iterdir()) != [f"frame-{n}.rgba" for n in range(1,5)]:
    raise SystemExit("unexpected session artifact, or frame while Activity was paused")
