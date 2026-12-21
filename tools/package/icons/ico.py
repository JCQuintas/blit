#!/usr/bin/env python3
"""Makes each program's icon for Windows, `<program>.ico` beside its picture
(docs/decisions/0059, 0060).

    python3 tools/package/icons/ico.py

An `.ico` holds the icon in the sizes Windows shows one in, here each as a PNG, which
Windows 10 and later read at any size. Windows gives an icon its whole square, so the
tile is cut out of the margin macOS wants around it first. The pictures are made smaller
by `sips`, which macOS has: run this on a Mac, after a picture changed.
"""

import pathlib
import struct
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# What a title bar, a taskbar, a folder's list and its big tiles take, at the usual
# scales of a display.
SIZES = (16, 24, 32, 48, 64, 256)
# The tile with its outline, of the picture's 1024 (the drawing has it from 96 to 928).
TILE = 832


def smaller(picture, scratch, size):
    """The picture's tile at `size` pixels, as the bytes of a PNG."""
    tile = pathlib.Path(scratch, "tile.png")
    small = pathlib.Path(scratch, "%d.png" % size)
    quiet = {"check": True, "capture_output": True}
    subprocess.run(["sips", "-c", str(TILE), str(TILE), str(picture), "--out", str(tile)], **quiet)
    subprocess.run(["sips", "-z", str(size), str(size), str(tile), "--out", str(small)], **quiet)
    return small.read_bytes()


def ico(pictures):
    """The file: a head, a line for each picture saying where it is, then the pictures."""
    head = struct.pack("<HHH", 0, 1, len(pictures))
    at = len(head) + 16 * len(pictures)
    lines = b""
    for size, data in pictures:
        # 256 is written as 0: a size is one byte.
        lines += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return head + lines + b"".join(data for _, data in pictures)


def main():
    for picture in sorted(HERE.glob("*.png")):
        with tempfile.TemporaryDirectory() as scratch:
            pictures = [(size, smaller(picture, scratch, size)) for size in SIZES]
        out = picture.with_suffix(".ico")
        out.write_bytes(ico(pictures))
        print("%s: %d bytes, %s" % (out.name, out.stat().st_size, ", ".join(map(str, SIZES))))


if __name__ == "__main__":
    main()
