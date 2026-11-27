#!/usr/bin/env python3
"""Turn a Retro Diffusion rd_animation__four_angle_walking gif into the
strip PNG dewdrop's Art wants: each frame cropped to its figure, resized
to --height, laid out in a uniform-cell horizontal strip.

    python scripts/rd_walk_strip.py art-prompts/raw/walk-player-v1/0.gif \
        assets/rd/player-walk.png --height 30

RD order is 4 directions x 4 frames: down, left, right, up (16 cells).
The view slices cells by index, so cells are all --cell-w x --height.
Needs Pillow.
"""
import argparse
import sys

from PIL import Image, ImageSequence


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("gif")
    ap.add_argument("out")
    ap.add_argument("--height", type=int, default=30)
    ap.add_argument("--cell-w", type=int, default=24)
    args = ap.parse_args()

    im = Image.open(args.gif)
    frames = []
    for f in ImageSequence.Iterator(im):
        f = f.convert("RGBA")
        box = f.getbbox()
        if not box:
            continue
        f = f.crop(box)
        h = args.height
        w = max(1, round(f.width * h / f.height))
        frames.append(f.resize((w, h), Image.NEAREST))
    if not frames:
        sys.exit("no opaque frames found")

    strip = Image.new("RGBA", (args.cell_w * len(frames), args.height))
    for i, f in enumerate(frames):
        # feet-center anchor: bottom edge of the cell, horizontally centred
        strip.paste(f, (i * args.cell_w + (args.cell_w - f.width) // 2,
                        args.height - f.height), f)
    strip.save(args.out)
    print(f"{len(frames)} frames, {args.cell_w}x{args.height} cells -> {args.out}")


if __name__ == "__main__":
    main()
