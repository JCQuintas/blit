"""Gives the narrow and the wide cut of Archivo beside itself a family name of their own.

As Archivo comes, the two are "Archivo ExtraCondensed" and "Archivo SemiExpanded". Windows
reads a width out of such a name and files both under the family "Archivo", and GPUI asks
for a family at its usual width only: neither was found there, and names and the
programs' own were drawn in the system's font (docs/decisions/0068). A family that says no
width, of one face that is as wide as its family is, is found everywhere by one name:
`theme::FONT_NARROW` and `theme::FONT_WIDE`.

usage: python3 crates/app/fonts/name_cuts.py

Run it on the files as Archivo gives them, or on what it made before: the same files come
out. Only what a font is called and how wide it says it is change; its outlines, its
copyright and its licence do not (the SIL Open Font License reserves no name of Archivo's).
The signature some files carry would no longer hold and is left out. Nothing but Python's
own library is needed."""
import pathlib
import struct

HERE = pathlib.Path(__file__).parent
# The file, the family it is to be, and that name as PostScript has it.
CUTS = [
    ("ArchivoExtraCondensed-ExtraBold.ttf", "Archivo Titles", "ArchivoTitles-Regular"),
    ("ArchivoSemiExpanded-ExtraBold.ttf", "Archivo Wordmark", "ArchivoWordmark-Regular"),
]
# What a font is called by: family, face, full name, PostScript name, and the family and
# face of fonts whose family has more faces than four.
CALLED = {1, 2, 4, 6, 16, 17, 21, 22}
WINDOWS, UNICODE, ENGLISH = 3, 1, 0x409


def padded(data):
    return data + b"\0" * (-len(data) % 4)


def checksum(data):
    data = padded(data)
    return sum(struct.unpack(f">{len(data) // 4}I", data)) & 0xFFFFFFFF


def tables(font):
    count = struct.unpack(">H", font[4:6])[0]
    found = {}
    for at in range(12, 12 + 16 * count, 16):
        tag, _, start, length = struct.unpack(">4s3I", font[at : at + 16])
        found[tag] = font[start : start + length]
    return found


def renamed(table, family, postscript):
    """The table of names with the font called `family`, and nothing else changed."""
    _, count, strings = struct.unpack(">3H", table[:6])
    records = []
    for at in range(6, 6 + 12 * count, 12):
        platform, encoding, language, name, length, start = struct.unpack(">6H", table[at : at + 12])
        if name not in CALLED:
            records.append((platform, encoding, language, name, table[strings + start :][:length]))
    for name, says in ((1, family), (2, "Regular"), (4, family), (6, postscript)):
        records.append((WINDOWS, UNICODE, ENGLISH, name, says.encode("utf-16-be")))
    records.sort(key=lambda record: record[:4])
    listed, text = b"", b""
    for platform, encoding, language, name, says in records:
        listed += struct.pack(">6H", platform, encoding, language, name, len(says), len(text))
        text += says
    return struct.pack(">3H", 0, len(records), 6 + len(listed)) + listed + text


def font(old, family, postscript):
    parts = tables(old)
    parts.pop(b"DSIG", None)
    parts[b"name"] = renamed(parts[b"name"], family, postscript)
    # As wide as its family is: the fifth of nine widths, the usual one.
    parts[b"OS/2"] = parts[b"OS/2"][:6] + struct.pack(">H", 5) + parts[b"OS/2"][8:]
    # The file's own sum is worked out last, with nothing in its place meanwhile.
    parts[b"head"] = parts[b"head"][:8] + bytes(4) + parts[b"head"][12:]
    count = len(parts)
    power = count.bit_length() - 1
    head = old[:4] + struct.pack(">4H", count, 16 << power, power, 16 * count - (16 << power))
    listed, body = b"", b""
    at = len(head) + 16 * count
    for tag in sorted(parts):
        data = parts[tag]
        if tag == b"head":
            adjust = at + len(body) + 8
        listed += struct.pack(">4s3I", tag, checksum(data), at + len(body), len(data))
        body += padded(data)
    whole = head + listed + body
    adjustment = (0xB1B0AFBA - checksum(whole)) & 0xFFFFFFFF
    return whole[:adjust] + struct.pack(">I", adjustment) + whole[adjust + 4 :]


if __name__ == "__main__":
    for file, family, postscript in CUTS:
        path = HERE / file
        new = font(path.read_bytes(), family, postscript)
        # Whatever is not a name is as it was, and the file's sum comes out as a font's must.
        before, after = tables(path.read_bytes()), tables(new)
        assert all(after[tag] == before[tag] for tag in after if tag not in (b"name", b"OS/2", b"head"))
        assert checksum(new) == 0xB1B0AFBA
        assert font(new, family, postscript) == new
        path.write_bytes(new)
        print(f"{file}: {family}, {len(new)} bytes")
