"""Makes `BlitSigns.ttf` beside itself: a font of the few signs the programs print that IBM
Plex Sans has no glyph for. They are the star before a rating and what is printed on the
four buttons of a PlayStation controller. A desktop finds such signs among the system's
fonts; a page has no way to those (docs/decisions/0055) and brings this one along.

usage: python3 crates/app/fonts/make_signs.py

The outlines are drawn here, on IBM Plex Sans's measures: 1000 units to the em, capital
letters 698 high. Nothing but Python's own library is needed, and the same file comes out
every time."""
import math
import pathlib
import struct

STROKE = 76
MIDDLE = 349  # Half the height of a capital letter.


def ring(points):
    """A closed outline of straight sides through `points`."""
    return [(round(x), round(y), True) for x, y in points]


def circle(x, y, radius, clockwise):
    """A circle as eight curves: a point on it, then the one its curve bends towards."""
    points = []
    for eighth in range(8):
        on = math.radians(90 - 45 * eighth)
        off = math.radians(90 - 45 * eighth - 22.5)
        reach = radius / math.cos(math.radians(22.5))
        points.append((round(x + radius * math.cos(on)), round(y + radius * math.sin(on)), True))
        points.append((round(x + reach * math.cos(off)), round(y + reach * math.sin(off)), False))
    return points if clockwise else points[::-1]


def square():
    outer, inner = 300, 300 - STROKE
    x = 80 + outer

    def sides(half):
        return [(x - half, MIDDLE + half), (x + half, MIDDLE + half), (x + half, MIDDLE - half), (x - half, MIDDLE - half)]

    return 2 * x, [ring(sides(outer)), ring(sides(inner)[::-1])]


def triangle():
    half, foot, top = 360, 37, 661  # A triangle of equal sides, 720 long.
    x = 60 + half
    corners = [(x, top), (x + half, foot), (x - half, foot)]
    within = (top - foot) / 3  # How far its middle is from each side.
    middle = foot + within
    scale = (within - STROKE) / within
    inner = [(x + (cx - x) * scale, middle + (cy - middle) * scale) for cx, cy in corners]
    return 2 * x, [ring(corners), ring(inner[::-1])]


def round_one():
    radius = 330
    x = 70 + radius
    return 2 * x, [circle(x, MIDDLE, radius, True), circle(x, MIDDLE, radius - STROKE, False)]


def star():
    outer, inner = 370, 370 * 0.382
    x, y = 392, 320
    points = []
    for tenth in range(10):
        angle = math.radians(90 - 36 * tenth)
        reach = inner if tenth % 2 else outer
        points.append((x + reach * math.cos(angle), y + reach * math.sin(angle)))
    return 2 * x, [ring(points)]


def cross():
    arm, k = 270, STROKE / 2 / math.sqrt(2)
    x = 70 + arm + k
    points = [
        (0, 2 * k), (arm - k, arm + k), (arm + k, arm - k),
        (2 * k, 0), (arm + k, k - arm), (arm - k, -arm - k),
        (0, -2 * k), (k - arm, -arm - k), (-arm - k, k - arm),
        (-2 * k, 0), (-arm - k, arm - k), (k - arm, arm + k),
    ]
    return round(2 * x), [ring([(x + px, MIDDLE + py) for px, py in points])]


# In the order of their numbers in Unicode, as the table of characters wants them.
SIGNS = [(0x25A1, square), (0x25B3, triangle), (0x25CB, round_one), (0x2605, star), (0x2715, cross)]


def padded(data):
    return data + bytes(-len(data) % 4)


def outline(contours):
    points = [point for contour in contours for point in contour]
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    data = struct.pack(">5h", len(contours), min(xs), min(ys), max(xs), max(ys))
    end = -1
    for contour in contours:
        end += len(contour)
        data += struct.pack(">H", end)
    data += struct.pack(">H", 0)  # No instructions.
    data += bytes(1 if on else 0 for _, _, on in points)
    for values in (xs, ys):
        last = 0
        for value in values:
            data += struct.pack(">h", value - last)
            last = value
    return padded(data), (min(xs), min(ys), max(xs), max(ys), len(points), len(contours))


def characters(codes):
    """Which glyph each character has: one stretch of the table for each, and its end."""
    count = len(codes) + 1
    whole = 1 << (count.bit_length() - 1)
    ends = codes + [0xFFFF]
    deltas = [(glyph + 1 - code) & 0xFFFF for glyph, code in enumerate(codes)] + [1]
    table = struct.pack(">7H", 4, 16 + 8 * count, 0, 2 * count, 2 * whole, whole.bit_length() - 1, 2 * (count - whole))
    table += struct.pack(f">{count}H", *ends) + struct.pack(">H", 0)
    table += struct.pack(f">{count}H", *ends) + struct.pack(f">{count}H", *deltas) + bytes(2 * count)
    # Once for Unicode, once for Windows: both read the same table.
    return struct.pack(">HH", 0, 2) + struct.pack(">HHI", 0, 3, 20) + struct.pack(">HHI", 3, 1, 20) + table


def names():
    said = {1: "Blit Signs", 2: "Regular", 3: "Blit Signs 1.0", 4: "Blit Signs", 5: "Version 1.0", 6: "BlitSigns"}
    records, text = b"", b""
    for number, name in sorted(said.items()):
        encoded = name.encode("utf-16-be")
        records += struct.pack(">6H", 3, 1, 0x409, number, len(encoded), len(text))
        text += encoded
    return struct.pack(">3H", 0, len(said), 6 + len(records)) + records + text


def checksum(data):
    data = padded(data)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def font():
    glyphs = [(500, b"", (0, 0, 0, 0, 0, 0))]  # What stands for a character it has not: nothing.
    for _, draw in SIGNS:
        advance, contours = draw()
        glyphs.append((advance, *outline(contours)))
    drawn = [box for _, _, box in glyphs[1:]]
    left, bottom = min(b[0] for b in drawn), min(b[1] for b in drawn)
    right, top = max(b[2] for b in drawn), max(b[3] for b in drawn)
    widest = max(advance for advance, _, _ in glyphs)
    spare = min(advance - box[2] for advance, _, box in glyphs[1:])

    glyf, loca = b"", struct.pack(">I", 0)
    for _, data, _ in glyphs:
        glyf += data
        loca += struct.pack(">I", len(glyf))
    codes = [code for code, _ in SIGNS]
    made = 3_880_000_000  # Seconds since 1904: the same every time, so that the file is.
    tables = {
        "OS/2": struct.pack(
            ">HhHHH10hh10s4I4sHHHhhhHH2IhhHHH",
            4, sum(advance for advance, _, _ in glyphs) // len(glyphs), 400, 5, 0,
            650, 600, 0, 75, 650, 600, 0, 350, 50, 300,
            0, bytes(10), 0, 0, 0, 0, b"BLIT", 0x40, codes[0], codes[-1],
            780, -220, 300, 1025, 275, 0, 0, 516, 698, 0, 0, 1,
        ),
        "cmap": characters(codes),
        "glyf": glyf,
        "head": struct.pack(
            ">4I2H2q4h2H3h",
            0x00010000, 0x00010000, 0, 0x5F0F3CF5, 0x0003, 1000, made, made,
            left, bottom, right, top, 0, 8, 2, 1, 0,
        ),
        "hhea": struct.pack(">I3hH11hH", 0x00010000, 1025, -275, 0, widest, left, spare, right, 1, 0, 0, 0, 0, 0, 0, 0, len(glyphs)),
        "hmtx": b"".join(struct.pack(">Hh", advance, box[0]) for advance, _, box in glyphs),
        "loca": loca,
        "maxp": struct.pack(
            ">IH13H", 0x00010000, len(glyphs),
            max(box[4] for box in drawn), max(box[5] for box in drawn), 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0,
        ),
        "name": names(),
        "post": struct.pack(">IIhhI4I", 0x00030000, 0, -75, 50, 0, 0, 0, 0, 0),
    }

    count = len(tables)
    whole = 1 << (count.bit_length() - 1)
    head = struct.pack(">I4H", 0x00010000, count, 16 * whole, whole.bit_length() - 1, 16 * (count - whole))
    at = len(head) + 16 * count
    listed, body = b"", b""
    for tag, data in sorted(tables.items()):
        listed += struct.pack(">4s3I", tag.encode(), checksum(data), at + len(body), len(data))
        body += padded(data)
    whole_file = head + listed + body
    # The file's own sum goes into `head`, eight bytes into that table.
    where = at + sum(len(padded(data)) for tag, data in sorted(tables.items()) if tag < "head") + 8
    adjustment = (0xB1B0AFBA - checksum(whole_file)) & 0xFFFFFFFF
    return whole_file[:where] + struct.pack(">I", adjustment) + whole_file[where + 4:]


if __name__ == "__main__":
    out = pathlib.Path(__file__).with_name("BlitSigns.ttf")
    out.write_bytes(font())
    print(f"{out.name}: {out.stat().st_size} bytes, {len(SIGNS)} signs")
