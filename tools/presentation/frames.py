"""python tools/presentation/frames.py FOLDER: what faces.mjs filmed, in one file."""
import sys
from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parents[2]
frames = [Image.open(one).convert("RGBA") for one in sorted(Path(sys.argv[1], "film").glob("*.png"))]
out = root / "docs/presentation/faces.webp"
frames[0].save(out, save_all=True, append_images=frames[1:], duration=42, loop=0, quality=82, method=4)
print(f"{len(frames)} frames, {out.stat().st_size // 1024} KB")
