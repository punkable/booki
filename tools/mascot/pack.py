"""Encode Blender's RGBA camera renders. WebP loop=1 plays once."""
from pathlib import Path
from PIL import Image

here = Path(__file__).resolve().parent
dest = here.parents[1] / "docs/mascot"
dest.mkdir(parents=True, exist_ok=True)
for i, name in enumerate(("happy", "content", "excited", "surprised", "sad")):
    def frame(j):
        with Image.open(here / f"portraits/{24*i+j:02}.png") as source:
            return source.convert("RGBA").resize((192, 192), Image.Resampling.LANCZOS)
    still = frame(1)
    still.save(dest / f"{name}.webp", quality=92)
    if i < 3 and (here / f"portraits/{24*i+24:02}.png").exists():
        still.save(dest / f"{name}-motion.webp", save_all=True,
                   append_images=[frame(j) for j in range(2, 25)],
                   quality=83, duration=42, loop=1)
