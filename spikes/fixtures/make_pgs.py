#!/usr/bin/env python3
"""Writes picture subtitles as Blu-ray discs have them (PGS, a `.sup` file): for each of the
seconds given, a caption that shows for four seconds. No tool here makes pictures out of
text, so a caption is a drawing: a white bar in a black frame near the bottom, with as many
yellow squares in it as it is the how-many-th caption. A player draws such subtitles itself;
a server that converts the video can only draw them into the picture.

usage: make_pgs.py <out.sup> <video width> <video height> <second> [<second>...]
"""
import struct
import sys

TRANSPARENT, BLACK, WHITE, YELLOW = 0, 1, 2, 3
# An entry is its number, then Y, Cr, Cb and how opaque it is.
PALETTE = bytes([BLACK, 16, 128, 128, 255, WHITE, 235, 128, 128, 255, YELLOW, 210, 146, 16, 255])
SHOWN_FOR = 4


def segment(kind, at, body):
    """One segment: when it applies, in 90 000ths of a second, what it is and what it holds."""
    return b"PG" + struct.pack(">IIBH", round(at * 90000), 0, kind, len(body)) + body


def run(colour, length):
    """`length` pixels of one colour, as the format writes them."""
    out = b""
    while length:
        part = min(length, 16383)
        length -= part
        if colour and part < 3:
            out += bytes([colour]) * part
        elif colour:
            out += bytes([0, 0x80 | part, colour]) if part < 64 else bytes([0, 0xC0 | part >> 8, part & 255, colour])
        else:
            out += bytes([0, part]) if part < 64 else bytes([0, 0x40 | part >> 8, part & 255])
    return out


def drawing(width, height, squares):
    """The caption, line by line: a frame, a bar, and `squares` squares in it."""
    lines = b""
    for y in range(height):
        row = []
        for x in range(width):
            edge = x < 2 or y < 2 or x >= width - 2 or y >= height - 2
            inside = 6 <= y < height - 6 and x >= 8 and (x - 8) % 16 < 10 and (x - 8) // 16 < squares
            row.append(BLACK if edge else YELLOW if inside else WHITE)
        start = 0
        for x in range(1, width + 1):
            if x == width or row[x] != row[start]:
                lines += run(row[start], x - start)
                start = x
        lines += b"\x00\x00"
    return lines


def caption(number, at, video):
    """What shows a caption at `at` and what takes it away again."""
    width, height = min(video[0] - 32, 16 * 6 + 16) // 2 * 2, 22
    x, y = (video[0] - width) // 2, video[1] - height - 12
    picture = drawing(width, height, number)
    window = struct.pack(">BBHHHH", 1, 0, x, y, width, height)
    # The screen's size, 24 pictures a second, which change this is, and what is on it.
    on_screen = lambda state, things: struct.pack(">HHBHBBBB", *video, 0x10, number * 2 - (1 if things else 0), state, 0, 0, len(things)) + b"".join(things)
    shown = [
        segment(0x16, at, on_screen(0x80, [struct.pack(">HBBHH", 0, 0, 0, x, y)])),
        segment(0x17, at, window),
        segment(0x14, at, bytes([0, 0]) + PALETTE),
        segment(0x15, at, struct.pack(">HBB", 0, 0, 0xC0) + (len(picture) + 4).to_bytes(3, "big") + struct.pack(">HH", width, height) + picture),
        segment(0x80, at, b""),
    ]
    gone = at + SHOWN_FOR
    taken_away = [segment(0x16, gone, on_screen(0x00, [])), segment(0x17, gone, window), segment(0x80, gone, b"")]
    return b"".join(shown + taken_away)


def main():
    out, width, height, *seconds = sys.argv[1:]
    video = (int(width), int(height))
    with open(out, "wb") as file:
        for number, second in enumerate(seconds, 1):
            file.write(caption(number, float(second), video))


if __name__ == "__main__":
    main()
