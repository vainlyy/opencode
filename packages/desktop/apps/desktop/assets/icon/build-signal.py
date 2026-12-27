"""Rebrand the desktop app icons with the existing NoLimitsAI brand mark (stdlib only).

Source assets (local only, no network): the brand mark geometry is copied verbatim from
`nolimitsai-live/src/public/logos/nolimitsai-signal.svg` (three polygons in a 32x32 viewBox) and
the colors are the live site's tokens from `nolimitsai-live/src/src/app/globals.css`:
`--signal-ink #101418` (icon ground), `--signal-ice #74e6ff` (mark), `--signal-on-ice #09181e`
(the "N"), `--signal-copper #ffae90` (corner). Nothing here invents artwork: the mark is the
site's mark, rasterized locally.

It replaces, in place, the icon binaries an asset directory already holds (art-512.png,
icon.png, icon-1024.png, icon.icns, icon.ico, the 32x32/64x64/128x128/128x128@2x tray slots and
linux/<size>.png); directories keep their own file sets. `.icns` goes through the system
`iconutil`, `.ico` is a PNG-in-ICO container (Windows Vista+ accepts PNG entries at every size).

Run: python3 build-signal.py <asset-dir> [...]   e.g.  icon-prod icon-dev icon
Then, for the beta channel's icons at the assets root:  python3 build-signal.py ..
"""
import math
import os
import struct
import subprocess
import sys
import tempfile
import zlib

INK = (0x10, 0x14, 0x18, 255)
ICE = (0x74, 0xE6, 0xFF, 255)
ON_ICE = (0x09, 0x18, 0x1E, 255)
COPPER = (0xFF, 0xAE, 0x90, 255)

# nolimitsai-signal.svg, verbatim, in its 32x32 viewBox.
HEX = [(2, 2), (22, 2), (30, 10), (30, 30), (10, 30), (2, 22)]
N = [(9, 22), (9, 10), (12, 10), (20, 18), (20, 10), (23, 10), (23, 22), (20, 22), (12, 14), (12, 22)]
TRI = [(24, 3.5), (29, 3.5), (29, 8.5)]

MARK = 0.72  # mark box as a fraction of the canvas; the shape itself spans 28/32 of it
RADIUS = 0.2255  # corner radius fraction of the canvas


def spans(poly, y):
    """Even-odd x-spans of a simple polygon on row y."""
    xs = []
    n = len(poly)
    for i in range(n):
        x0, y0 = poly[i]
        x1, y1 = poly[(i + 1) % n]
        if (y0 <= y < y1) or (y1 <= y < y0):
            xs.append(x0 + (y - y0) * (x1 - x0) / (y1 - y0))
    xs.sort()
    return zip(xs[0::2], xs[1::2])


def inside_rounded(x, y, s):
    r = RADIUS * s
    dx = min(x, s - x)
    dy = min(y, s - y)
    if dx >= r or dy >= r:
        return True
    cx = r if x < s / 2 else s - r
    cy = r if y < s / 2 else s - r
    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def render(size, ss):
    """Topmost-layer coverage per subpixel, box-averaged down to `size`."""
    big = size * ss
    scale = MARK * big / 32.0  # viewBox unit -> subpixel px
    off = (big - MARK * big) / 2.0
    buf = bytearray(big * big * 4)

    def paint(poly, rgba):
        for row in range(big):
            yv = (row + 0.5 - off) / scale
            for a, b in spans(poly, yv):
                i0 = max(0, int((off + a * scale) // 1))
                i1 = min(big, int(math.ceil(off + b * scale)))
                if i1 > i0:
                    base = row * big * 4 + i0 * 4
                    buf[base:base + (i1 - i0) * 4] = rgba * (i1 - i0)

    # Ground first: the rounded square, then the mark on top of it.
    r = RADIUS * big
    for row in range(big):
        y = row + 0.5
        d = min(y, big - y)
        if d >= r:
            lo, hi = 0.0, big
        else:
            c = math.sqrt(r * r - (r - d) * (r - d))
            lo, hi = r - c, big - (r - c)
        i0, i1 = int(math.ceil(lo)), int(math.floor(hi)) + 1
        if i1 > i0:
            base = row * big * 4 + i0 * 4
            buf[base:base + (i1 - i0) * 4] = INK * (i1 - i0)
    paint(HEX, ICE)
    paint(N, ON_ICE)
    paint(TRI, COPPER)
    out = bytearray(size * size * 4)
    inv = 1.0 / (ss * ss)
    for oy in range(size):
        for ox in range(size):
            p = (oy * size + ox) * 4
            r_ = g_ = b_ = a_ = 0
            for sy in range(ss):
                base = ((oy * ss + sy) * big + ox * ss) * 4
                for sx in range(ss):
                    q = base + sx * 4
                    r_ += buf[q]
                    g_ += buf[q + 1]
                    b_ += buf[q + 2]
                    a_ += buf[q + 3]
            if a_:
                out[p:p + 4] = bytes((int(r_ * inv), int(g_ * inv), int(b_ * inv), int(a_ * inv)))
    return bytes(out)


def png(data, size):
    raw = b"".join(b"\x00" + data[y * size * 4:(y + 1) * size * 4] for y in range(size))

    def chunk(tag, payload):
        c = tag + payload
        return struct.pack(">I", len(payload)) + c + struct.pack(">I", zlib.crc32(c) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def ico(entries):
    head = struct.pack("<HHH", 0, 1, len(entries))
    body = b""
    offset = len(head) + 16 * len(entries)
    dirs = b""
    for size, blob in entries:
        dirs += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(blob), offset)
        body += blob
        offset += len(blob)
    return head + dirs + body


SLOTS = [(16, "icon_16x16.png"), (32, "icon_16x16@2x.png"), (32, "icon_32x32.png"),
         (64, "icon_32x32@2x.png"), (128, "icon_128x128.png"), (256, "icon_128x128@2x.png"),
         (256, "icon_256x256.png"), (512, "icon_256x256@2x.png"), (512, "icon_512x512.png"),
         (1024, "icon_512x512@2x.png")]
ICO_SIZES = [256, 128, 96, 64, 48, 40, 32, 24, 20, 16]
LINUX = [16, 22, 24, 32, 48, 64, 128, 256]


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    for arg in sys.argv[1:]:
        d = next(
            (c for c in (arg if os.path.isabs(arg) else os.path.join(os.getcwd(), arg),
                         os.path.join(here, arg), os.path.join(here, "..", arg))
             if os.path.isdir(c)),
            None,
        )
        if d is None:
            sys.exit(f"no asset dir for {arg}")
        cache = {}

        def get(size):
            if size not in cache:
                cache[size] = png(render(size, 4 if size <= 256 else (3 if size == 512 else 2)), size)
            return cache[size]

        written = []
        for name, size in (("art-512.png", 512), ("icon.png", 512), ("icon-1024.png", 1024)):
            if os.path.exists(os.path.join(d, name)):
                open(os.path.join(d, name), "wb").write(get(size))
                written.append(name)
        for slot in ("32x32.png", "64x64.png", "128x128.png", "128x128@2x.png"):
            if os.path.exists(os.path.join(d, slot)):
                open(os.path.join(d, slot), "wb").write(get(int(slot.split("x")[0])))
                written.append(slot)
        if os.path.exists(os.path.join(d, "linux")):
            for s in LINUX:
                p = os.path.join(d, "linux", f"{s}.png")
                if os.path.exists(p):
                    open(p, "wb").write(get(s))
                    written.append(f"linux/{s}.png")
        if os.path.exists(os.path.join(d, "icon.ico")):
            open(os.path.join(d, "icon.ico"), "wb").write(ico([(s, get(s)) for s in ICO_SIZES]))
            written.append("icon.ico")
        if os.path.exists(os.path.join(d, "icon.icns")):
            with tempfile.TemporaryDirectory() as t:
                setdir = os.path.join(t, "icon.iconset")
                os.mkdir(setdir)
                for s, name in SLOTS:
                    open(os.path.join(setdir, name), "wb").write(get(s))
                subprocess.run(["iconutil", "-c", "icns", setdir, "-o", os.path.join(d, "icon.icns")], check=True)
                written.append("icon.icns")
        print(f"{os.path.relpath(d, here)}: {len(written)} files rewritten")


if __name__ == "__main__":
    main()