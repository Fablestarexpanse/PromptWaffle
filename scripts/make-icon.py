"""Writes the app icon (icon.ico, icon.png) from the logo in logo.svg:
nine rounded squares under one diagonal gradient. Drawn here rather than
rasterised from the SVG so it needs only Pillow; the glow is left out, it
turns to mud at 16 px. Run from the repo root after the logo changes."""
from PIL import Image, ImageDraw

A = "rust/app/assets/"
STOPS = [(0x63, 0x66, 0xF1), (0x3B, 0x82, 0xF6), (0x8B, 0x5C, 0xF6)]


def logo(size, ss=4):
    n = size * ss
    grad = Image.new("RGB", (n, n))
    px = grad.load()
    for y in range(n):
        for x in range(n):
            t = (x + y) / (2 * (n - 1)) * 2
            a, b = (STOPS[0], STOPS[1]) if t < 1 else (STOPS[1], STOPS[2])
            t -= int(t >= 1)
            px[x, y] = tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))
    mask = Image.new("L", (n, n), 0)
    d = ImageDraw.Draw(mask)
    # The SVG's 180 squares on a 210 pitch, margin trimmed from 100 to 40
    # of 720 so the mark fills the icon.
    u = n / 680
    for r in range(3):
        for c in range(3):
            x, y = (30 + 210 * c) * u, (30 + 210 * r) * u
            d.rounded_rectangle([x, y, x + 180 * u, y + 180 * u], 40 * u, fill=255)
    out = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    out.paste(grad, (0, 0), mask)
    return out.resize((size, size), Image.LANCZOS)


sizes = [16, 24, 32, 48, 64, 128, 256]
imgs = [logo(s) for s in sizes]
imgs[-1].save(A + "icon.ico", sizes=[(s, s) for s in sizes], append_images=imgs[:-1])
logo(512, 2).save(A + "icon.png")
