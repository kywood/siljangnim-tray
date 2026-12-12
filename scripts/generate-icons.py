#!/usr/bin/env python3
"""Generate app/tray/store icons (PNG + ICO) with stdlib only.
Icons are generated at build time so the repo stays text-only."""
import struct, zlib, os, math

ROOT = os.path.join(os.path.dirname(__file__), "..")

def png(w, h, rgba_rows):
    raw = b"".join(b"\x00" + row for row in rgba_rows)
    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw))
            + chunk(b"IEND", b""))

def draw(w, h, badge=False):
    rows = []
    cx, cy, r = w/2, h/2, min(w, h)*0.30
    bx, by, br = w*0.78, h*0.22, min(w, h)*0.16
    for y in range(h):
        row = bytearray()
        for x in range(w):
            # rounded-corner blue background
            m = min(w, h)*0.12
            inside = True
            for (qx, qy) in [(m,m),(w-m,m),(m,h-m),(w-m,h-m)]:
                if (x<qx if qx==m else x>qx) and (y<qy if qy==m else y>qy):
                    if math.hypot(x-qx, y-qy) > m: inside = False
            if not inside:
                row += bytes((0,0,0,0)); continue
            px = (37, 99, 235, 255)
            if math.hypot(x-cx, y-cy) <= r:
                px = (255,255,255,255)
            if badge and math.hypot(x-bx, y-by) <= br:
                px = (239,68,68,255)
            row += bytes(px)
        rows.append(bytes(row))
    return png(w, h, rows)

def write(path, data):
    p = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "wb").write(data)
    print("wrote", path, len(data))

for size, name in [(32,"32x32.png"),(128,"128x128.png"),(256,"128x128@2x.png"),(512,"icon.png")]:
    write(f"src-tauri/icons/{name}", draw(size, size))
write("src-tauri/icons/tray.png", draw(64, 64))
write("src-tauri/icons/tray-badge.png", draw(64, 64, badge=True))

# ICO embedding PNGs
imgs = [(16, draw(16,16)), (32, draw(32,32)), (48, draw(48,48)), (256, draw(256,256))]
header = struct.pack("<HHH", 0, 1, len(imgs))
offset = 6 + 16*len(imgs); entries = b""; blobs = b""
for size, data in imgs:
    entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
    blobs += data; offset += len(data)
write("src-tauri/icons/icon.ico", header + entries + blobs)

write("store/assets/Square44x44Logo.png", draw(44,44))
write("store/assets/Square150x150Logo.png", draw(150,150))
write("store/assets/Wide310x150Logo.png", draw(310,150))
write("store/assets/StoreLogo.png", draw(50,50))
