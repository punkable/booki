"""python tools/presentation/frames.py FOLDER [moves]: what faces.mjs, or moves.mjs, filmed, in one file."""
import sys
from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parents[2]
frames = [Image.open(one).convert("RGBA") for one in sorted(Path(sys.argv[1], "film").glob("*.png"))]
name = sys.argv[2] if len(sys.argv) > 2 else "faces"
out = root / f"docs/presentation/{name}.webp"
frames[0].save(out, save_all=True, append_images=frames[1:], duration=50 if name == "moves" else 42, loop=0, quality=82, method=4)
print(f"{len(frames)} frames, {out.stat().st_size // 1024} KB")
