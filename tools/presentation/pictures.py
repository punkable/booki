"""The pictures of the README, from what scripts/readme-windows.ps1 took of
Booki on a real Windows (the CI run with measure "readme"):

    python tools/presentation/pictures.py FOLDER

Nothing is drawn here: they are cut, made smaller and put side by side.
Needs Pillow."""
import hashlib
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

root = Path(__file__).resolve().parents[2]
out = root / "docs" / "presentation"
taken = Path(sys.argv[1])
VERSION = json.loads((root / "package.json").read_text("utf8"))["version"]


def shot(name):
    return Image.open(taken / f"{name}.png").convert("RGB")


def round_corners(image, radius, ground):
    mask = Image.new("L", image.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, image.width - 1, image.height - 1), radius, fill=255)
    whole = Image.new("RGB", image.size, ground)
    whole.paste(image, (0, 0), mask)
    return whole


def save(image, name, width=1600):
    if image.width > width:
        image = image.resize((width, round(image.height * width / image.width)), Image.LANCZOS)
    image.save(out / f"{name}.jpg", quality=88, optimize=True, progressive=True)


def middle(image, wide, tall, up=0):
    """A piece of the lower middle: what is around Booki is only wallpaper."""
    left = (image.width - wide) // 2
    low = image.height - up
    return image.crop((left, low - tall, left + wide, low))


def grid(images, columns, gap=16, ground=(13, 17, 23)):
    wide, tall = images[0].size
    rows = -(-len(images) // columns)
    whole = Image.new("RGB", (columns * wide + (columns + 1) * gap, rows * tall + (rows + 1) * gap), ground)
    for nth, image in enumerate(images):
        place = (gap + (nth % columns) * (wide + gap), gap + (nth // columns) * (tall + gap))
        whole.paste(round_corners(image, 14, ground), place)
    return whole


def clip(name, width, frames):
    images = [Image.open(taken / f"clip-{name}" / f"{n:03}.png").convert("RGB") for n in range(*frames)]
    size = (width, round(images[0].height * width / images[0].width))
    images = [image.resize(size, Image.LANCZOS) for image in images]
    images[0].save(out / f"clip-{name}.webp", save_all=True, append_images=images[1:], duration=[50] * (len(images) - 1) + [900], loop=0, quality=72, method=6)


pictures = {
    "hero-en": lambda: middle(shot("hero-light"), 1500, 640),
    "dark-en": lambda: grid([middle(shot("hero-dark"), 1500, 640), middle(shot("group-dark"), 1500, 640)], 2),
    "settings-en": lambda: settings("home-light", "appearance-light"),
    "looks-en": lambda: settings("appearance-dark", "styles-dark"),
    "groups-en": lambda: grid([middle(shot("group-light"), 1500, 640), middle(shot("gallery-light"), 1500, 640)], 2),
    "widgets-en": lambda: grid([middle(shot(name), 1500, 640) for name in ("system-dark", "notes-dark", "devices-light", "focus-light")], 2),
    "island-en": lambda: grid([notch(n) for n in (8, 40, 70)], 3),
}


def settings(one, other):
    return grid([window(one), window(other)], 2)


def window(name):
    """Settings alone: where it is was written down as it was taken."""
    box = json.loads((taken / "windows.json").read_text("utf-8-sig"))[name]
    return shot(name).crop((box[0], box[1], box[0] + box[2], box[1] + box[3]))


def notch(n):
    image = Image.open(taken / "clip-notch" / f"{n:03}.png").convert("RGB")
    return image.crop((image.width // 2 - 260, image.height - 210, image.width // 2 + 260, image.height))


for name, make in pictures.items():
    save(make(), name)
clip("magnify", 1000, (0, 70))
clip("folders", 1000, (0, 90))
clip("notch", 760, (0, 90))

files = {f"docs/presentation/{name}.jpg": hashlib.sha256((out / f"{name}.jpg").read_bytes()).hexdigest() for name in pictures}
(out / "release-captures.json").write_text(json.dumps({"version": VERSION, "edition": "official", "kind": "Booki on a real Windows, with made-up notes, tasks and readings", "files": files}, indent=2) + "\n", "utf8")
print(f"{len(files)} pictures and 3 clips for {VERSION}")
