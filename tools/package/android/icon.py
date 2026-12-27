#!/usr/bin/env python3
"""Makes the icon Android wants from Blitfin's drawing (docs/decisions/0059, 0080): the
blocks alone, as a drawing of Android's own, over the tile's colour. A launcher cuts
such an icon to its own shape; a picture with a tile in it gets a white plate around it.

    python3 tools/package/android/icon.py <drawing.svg> <folder of resources>

Writes there `drawable/icon_blocks.xml`, `mipmap-anydpi-v26/icon.xml` (the icon: the
blocks over `@color/ground`, and the blocks alone for a launcher that colours icons
itself) and `values/ground.xml`.
"""

import pathlib
import re
import sys

# Of a drawing 108 wide a launcher shows the middle 72 at most, and what is within a
# circle 66 across whatever its shape: the blocks' square, corners and all, fits in that.
SMALLER = 0.75

drawing, resources = sys.argv[1], pathlib.Path(sys.argv[2])
RECT = r'<rect x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)" rx="([\d.]+)" fill="(#[0-9a-fA-F]{6})"'
rects = re.findall(RECT, pathlib.Path(drawing).read_text())
if len(rects) < 2:
    sys.exit(f"{drawing}: no tile and blocks found in it")
# The tile first, which is the ground; the rest are the blocks.
ground, blocks = rects[0][5], rects[1:]


def block(x, y, wide, high, corner, fill):
    x, y, wide, high, corner = (float(number) for number in (x, y, wide, high, corner))
    across, down = wide - 2 * corner, high - 2 * corner
    turn = f"a{corner:g},{corner:g} 0 0 1"
    path = (
        f"M{x + corner:g},{y:g} h{across:g} {turn} {corner:g},{corner:g} v{down:g} "
        f"{turn} {-corner:g},{corner:g} h{-across:g} {turn} {-corner:g},{-corner:g} "
        f"v{-down:g} {turn} {corner:g},{-corner:g} z"
    )
    return f'        <path android:fillColor="{fill}" android:pathData="{path}" />'


android = 'xmlns:android="http://schemas.android.com/apk/res/android"'
files = {
    "drawable/icon_blocks.xml": f"""<vector {android}
    android:width="108dp" android:height="108dp"
    android:viewportWidth="1024" android:viewportHeight="1024">
    <group android:pivotX="512" android:pivotY="512"
        android:scaleX="{SMALLER}" android:scaleY="{SMALLER}">
{chr(10).join(block(*rect) for rect in blocks)}
    </group>
</vector>
""",
    "mipmap-anydpi-v26/icon.xml": f"""<adaptive-icon {android}>
    <background android:drawable="@color/ground" />
    <foreground android:drawable="@drawable/icon_blocks" />
    <monochrome android:drawable="@drawable/icon_blocks" />
</adaptive-icon>
""",
    "values/ground.xml": f"""<resources>
    <color name="ground">{ground}</color>
</resources>
""",
}
for name, text in files.items():
    file = resources / name
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text('<?xml version="1.0" encoding="utf-8"?>\n' + text)
