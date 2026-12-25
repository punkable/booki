"""What moves in the README, and the notch, from what
scripts/readme-windows.ps1 took of Booki on a real Windows:

    python tools/presentation/clips.py FOLDER

Needs Pillow. Run it before pictures.mjs, which writes down every picture."""
import sys
from pathlib import Path

from PIL import Image

out = Path(__file__).resolve().parents[2] / "docs" / "presentation"
taken = Path(sys.argv[1])


def frames(name, every):
    return [Image.open(taken / f"clip-{name}" / f"{n:03}.png").convert("RGB") for n in every]


def clip(name, width, every, each=50):
    images = frames(name, every)
    size = (width, round(images[0].height * width / images[0].width))
    images = [image.resize(size, Image.LANCZOS) for image in images]
    images[0].save(out / f"clip-{name}.webp", save_all=True, append_images=images[1:], duration=[each] * (len(images) - 1) + [900], loop=0, quality=76, method=6)


def notch(every):
    """The same water three times: at rest, one line, open."""
    whole = Image.new("RGB", (1600, 427))
    for n, image in enumerate(frames("notch", every)):
        left = image.width // 2 - 200
        part = image.crop((left, image.height - 320, left + 400, image.height))
        whole.paste(part.resize((534, 427), Image.LANCZOS), (n * 533, 0))
    whole.save(out / "island-en.jpg", quality=90, optimize=True, progressive=True)


clip("magnify", 1000, range(0, 110))
clip("folders", 1000, range(0, 90))
clip("notch", 760, range(0, 90))
clip("assistant", 1000, range(0, 250, 2), 100)
notch((8, 34, 70))
