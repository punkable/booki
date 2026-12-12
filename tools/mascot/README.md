# Booki portraits

Open [Booki.blend](Booki.blend) in Blender 4.3. The five timeline markers select happy, content, excited, surprised and sad expressions. The model uses an original continuous mesh for the head and muzzle, based on the profile in [Booki’s logo](../../assets/brand/svg/isotype.svg).

To reproduce the portraits from the repository root with Blender and Pillow installed, run the following commands. The first one recreates the Blender file from source, so save any manual changes separately first.

```sh
blender -b -t 2 -P tools/mascot/booki.py -- 1 120
python tools/mascot/pack.py
```

The WebP files in [docs/mascot](../../docs/mascot) are for the README. The first three expressions have a single 24-frame animation. The installer and app have no dependency on Blender, Pillow or these images.
