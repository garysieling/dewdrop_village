#!/usr/bin/env python3
"""Slice the generated pet + hat raws into assets/rd/.

Pets: art-prompts/raw/pet-<species>-<breed>-v1/{0,1}.png ->
assets/rd/pet-<species>-<variant>.png, cropped to alpha, scaled to a
per-species target height (parrot small, horse big - matching how the
procedural sprites read next to the 24px farmer).

Hats: art-prompts/raw/hat-<style>-v1/{0,1}.png -> assets/rd/hat-<style>.png,
cropped to alpha, scaled to ~9px tall for compositing onto figure()'s head.

Picks the candidate with the largest opaque alpha coverage (most likely
to be the clean subject, not a stray blob). Needs Pillow.
"""
import os
import sys

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAW = os.path.join(ROOT, "art-prompts", "raw")
OUT = os.path.join(ROOT, "assets", "rd")

# breed name -> variant index, per species (PET_KINDS order)
BREEDS = {
    "parrot": ["green", "red", "blue", "rainbow"],
    "dog": ["lab", "spot", "pug", "collie"],
    "cat": ["tabby", "black", "white", "ginger"],
    "horse": ["bay", "black", "palomino", "grey"],
}
# target sprite heights in world px (player figure is 24 tall; a horse
# rides taller than a person, dogs/cats/parrots smaller)
PET_H = {"parrot": 14, "dog": 18, "cat": 16, "horse": 30}
PET_MAX_W = {"parrot": 22, "dog": 30, "cat": 26, "horse": 38}
HAT_H = 9
HAT_MAX_W = 18


def alpha_crop(im):
    bbox = im.getchannel("A").getbbox()
    return im.crop(bbox) if bbox else im


def coverage(im):
    a = im.getchannel("A")
    return sum(1 for v in a.getdata() if v > 128)


def dir_candidates(gen_id):
    """Raw dirs for an id, newest style first: --force re-runs land in
    timestamped siblings (<id>-<timestamp>) that beat the original
    <id>/ dir."""
    sibs = sorted(
        (d for d in os.listdir(RAW)
         if d.startswith(gen_id + "-20") and os.path.isdir(os.path.join(RAW, d))),
        reverse=True,
    )
    return sibs or [gen_id]


def best_raw(gen_id):
    """Pick the highest-alpha-coverage candidate in the newest raw dir."""
    for d in dir_candidates(gen_id):
        cands = []
        for n in ("0.png", "1.png"):
            p = os.path.join(RAW, d, n)
            if os.path.exists(p):
                cands.append((coverage(Image.open(p).convert("RGBA")), p))
        if cands:
            return max(cands)[1]
    return None


def fit(im, h, max_w):
    """Scale so height == h, then shrink further if wider than max_w."""
    w = max(1, round(im.width * h / im.height))
    if w > max_w:
        h = max(1, round(h * max_w / w))
        w = max_w
    return im.resize((w, h), Image.NEAREST)


def main():
    os.makedirs(OUT, exist_ok=True)
    made = []
    for species, breeds in BREEDS.items():
        for v, breed in enumerate(breeds):
            gen_id = f"pet-{species}-{breed}-v1"
            src = best_raw(gen_id)
            if not src:
                print(f"skip {gen_id}: no raw")
                continue
            im = alpha_crop(Image.open(src).convert("RGBA"))
            im = fit(im, PET_H[species], PET_MAX_W[species])
            name = f"pet-{species}-{v}.png"
            im.save(os.path.join(OUT, name))
            made.append((name, im.size))
    for style in ("straw", "cap", "beanie"):
        gen_id = f"hat-{style}-v1"
        src = best_raw(gen_id)
        if not src:
            print(f"skip {gen_id}: no raw")
            continue
        im = alpha_crop(Image.open(src).convert("RGBA"))
        im = fit(im, HAT_H, HAT_MAX_W)
        name = f"hat-{style}.png"
        im.save(os.path.join(OUT, name))
        made.append((name, im.size))
    for name, size in made:
        print(f"{name}: {size[0]}x{size[1]}")
    print(f"{len(made)} sprites -> {OUT}")


if __name__ == "__main__":
    sys.exit(main())
