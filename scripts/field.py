"""Draws assets/field.png, the picture behind every page's title: a potato powering a PC with four Robloxes open, in digits.
Needs numpy, Pillow and a bold Geist Mono: python scripts/field.py GeistMono-Bold.ttf, then move field.png into assets."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

W, H, K = 1800, 640, 2          # the page's own size, and how much bigger it's drawn first
CELL, RAMP = 8, '.:1742053689$'
PAGE = '#07080c'
rgb = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], float)
yy, xx = np.mgrid[0:H * K, 0:W * K] / K


def ramp(t, stops):
    t = np.clip(t, 0, 1)
    return np.stack([np.interp(t, [s for s, _ in stops], [rgb(c)[k] for _, c in stops]) for k in range(3)], -1)


def shape(img, pts, color):
    d = ImageDraw.Draw(img)
    d.polygon([(x * K, y * K) for x, y in pts], fill=color)


def cloud(img, top, low, puffs):
    """Round puffs in one color that gets darker towards the bottom."""
    m = Image.new('L', img.size, 0)
    d = ImageDraw.Draw(m)
    for x, y, r in puffs:
        d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=255)
    y0, y1 = min(y - r for _, y, r in puffs), max(y for _, y, _ in puffs)
    img.paste(Image.fromarray(ramp((yy - y0) / (y1 - y0), [(0, top), (1, low)]).astype('uint8')), mask=m)


def warp(img, art, quad):
    """Puts the flat picture `art` on the four corners `quad`."""
    w, h = art.size
    a, b = [], []
    for (x, y), (u, v) in zip([(x * K, y * K) for x, y in quad], [(0, 0), (w, 0), (w, h), (0, h)]):
        a += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]
        b += [u, v]
    c = np.linalg.solve(np.array(a, float), np.array(b, float))
    flat = art.transform(img.size, Image.PERSPECTIVE, c, Image.BICUBIC)
    img.paste(flat, mask=flat.getchannel('A'))


def front():
    """The PC's front: a white shell, and four games on its screen."""
    im = Image.new('RGBA', (800, 660), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([0, 0, 799, 659], 46, fill='#f3f1ec')
    d.rounded_rectangle([50, 48, 750, 540], 40, fill='#b9b2b6')
    d.rounded_rectangle([64, 62, 736, 528], 34, fill='#0a1024')
    for i, (sky, sun, hill, near, shirt) in enumerate([('#3b82f6', '#f6f4ef', '#34d399', '#15803d', '#f6f4ef'), ('#fb923c', '#fde68a', '#b45309', '#7c2d12', '#1e3a8a'),
                                                 ('#a78bfa', '#f6f4ef', '#6d28d9', '#4c1d95', '#f472b6'), ('#38bdf8', '#fef3c7', '#fbbf24', '#d97706', '#f6f4ef')]):
        t = Image.new('RGBA', (306, 202), sky)
        g = ImageDraw.Draw(t)
        g.ellipse([212, 24, 268, 80], fill=sun)
        g.polygon([(0, 202), (0, 120), (90, 84), (190, 134), (306, 100), (306, 202)], fill=hill)
        g.rectangle([0, 164, 306, 202], fill=near)
        g.rectangle([98, 60, 152, 112], fill='#fde2b8')      # the player, blocks like in Roblox
        g.rectangle([74, 116, 176, 202], fill=shirt)
        x, y = 86 + (i % 2) * 322, 84 + (i // 2) * 218
        m = Image.new('L', t.size, 0)
        ImageDraw.Draw(m).rounded_rectangle([0, 0, 305, 201], 18, fill=255)
        im.paste(t, (x, y), m)
    d.rounded_rectangle([60, 580, 200, 604], 12, fill='#b9b2b6')
    d.ellipse([690, 570, 734, 614], fill='#4ade80')
    return im


def potato(img, cx, cy, a, b, tilt):
    """A lumpy egg cut into flat faces, lit from the top left."""
    r = np.random.default_rng(7)
    c, s = np.cos(tilt), np.sin(tilt)
    u, v = ((xx - cx) * c + (yy - cy) * s) / a, (-(xx - cx) * s + (yy - cy) * c) / b
    th = np.arctan2(v, u)
    q = np.hypot(u, v) / (1 + .05 * np.cos(2 * th + .5) + .045 * np.cos(3 * th + 2.0) + .02 * np.cos(5 * th))
    inside = q < 1
    # flat faces: every spot takes the light of the nearest of these points
    pts = [(ang + r.uniform(-.2, .2), rad) for rad, n in [(0, 1), (.42, 6), (.8, 11)] for ang in np.linspace(0, 2 * np.pi, n, endpoint=False)]
    pu, pv = np.array([rad * np.cos(g) for g, rad in pts]), np.array([rad * np.sin(g) for g, rad in pts])
    face = np.argmin(np.stack([(u - x) ** 2 + (v - y) ** 2 for x, y in zip(pu, pv)]), 0)
    nx, ny = pu * c - pv * s, pu * s + pv * c
    lit = np.clip(-nx * .62 - ny * .74 + np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1)) * .34, 0, 1)
    tone = ramp(.16 + .84 * lit / lit.max(), [(0, '#7a4a26'), (.35, '#ad7539'), (.65, '#dca45e'), (1, '#f0cb8e')])[face]
    for x, y, e in [(-.62, -.02, .1), (-.2, -.42, .085), (.02, .12, .12), (.62, -.12, .1), (.34, .5, .1), (-.34, .52, .08), (.42, -.5, .07)]:
        tone = np.where((((u - x) / e) ** 2 + ((v - y) / (e * .7)) ** 2 < 1)[..., None], rgb('#3d2110'), tone)
    out = np.where(inside[..., None], tone, np.asarray(img).astype(float))
    return Image.fromarray(out.astype('uint8'))


def wire(img, pts, color, w):
    """A smooth cable through four control points."""
    t = np.linspace(0, 1, 160)[:, None]
    p0, p1, p2, p3 = (np.array(p, float) for p in pts)
    line = (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t ** 2 * p2 + t ** 3 * p3
    d = ImageDraw.Draw(img)
    for x, y in line:
        d.ellipse([(x - w) * K, (y - w) * K, (x + w) * K, (y + w) * K], fill=color)


def scene():
    img = Image.fromarray(ramp((xx - 520) / 1280 - (yy - H * .5) / 2600, [(0, PAGE), (.25, '#0b1538'), (.55, '#13296a'), (1, '#1c46b0')]).astype('uint8'))
    cloud(img, '#5f6fb4', '#33499a', [(1130, 118, 26), (1172, 100, 36), (1216, 116, 28), (1090, 126, 16), (1250, 126, 16)])
    cloud(img, '#8f93bd', '#4a68b8', [(1700, 330, 70), (1780, 290, 90), (1620, 390, 80), (1500, 420, 80), (1380, 430, 70), (1800, 420, 120)])
    # the PC: its back first, then its white front
    shape(img, [(1630, 66), (1716, 96), (1712, 318), (1628, 362)], '#6f6a86')
    shape(img, [(1262, 52), (1360, 22), (1716, 96), (1630, 66)], '#c9c3d6')
    shape(img, [(1390, 360), (1520, 356), (1546, 408), (1364, 412)], '#a79da6')
    warp(img, front(), [(1262, 50), (1632, 66), (1630, 362), (1264, 382)])
    cloud(img, '#a3a4c4', '#5b7fd0', [(840, 452, 40), (900, 434, 54), (950, 424, 66), (1060, 440, 62), (1160, 452, 56), (1250, 440, 52), (1340, 446, 48), (1440, 442, 58), (1560, 446, 60), (1660, 440, 70), (1770, 440, 80), (960, 530, 110), (1100, 530, 120), (1300, 530, 120), (1500, 530, 120), (1700, 530, 130)])
    img = potato(img, 1058, 274, 160, 114, -.3)
    # a copper nail and a zinc one, each with a clip and its wire, like a school potato battery
    for x, y, nail, clip, path in [(980, 104, '#f08a4b', '#22c55e', [(986, 82), (1000, -20), (1190, -10), (1268, 120)]),
                                   (1152, 84, '#dfe3f2', '#f3f1ec', [(1158, 62), (1180, 20), (1200, 220), (1268, 240)])]:
        shape(img, [(x, y), (x + 15, y), (x + 21, y + 108), (x + 6, y + 108)], nail)
        wire(img, path, clip, 5.5)
        shape(img, [(x - 9, y - 26), (x + 22, y - 26), (x + 27, y + 22), (x - 6, y + 22)], clip)
    return img.resize((W, H), Image.LANCZOS)


def digits(src, font):
    """The picture in digits, the way the website draws its plane, faded into the page on the left and at the bottom."""
    small = np.asarray(src.resize((W // CELL, H // CELL), Image.BOX)).astype(float)
    rnd = np.random.default_rng(1)
    base = np.asarray(src.filter(ImageFilter.GaussianBlur(CELL * .7))).astype(float) * .5 + rgb(PAGE) * .5
    out = Image.fromarray(base.astype('uint8'))
    d = ImageDraw.Draw(out)
    for y in range(small.shape[0]):
        for x in range(small.shape[1]):
            c = small[y, x]
            lum = float(c @ np.array([.35, .45, .2])) / 255
            if lum < .05:
                continue
            n = int(np.clip(lum ** .6 * len(RAMP) + rnd.random() * 1.6 - (0 if lum > .75 else .6), 0, len(RAMP) - 1))
            up = 1.22 if lum > .3 else 1
            d.text((x * CELL + CELL / 2, y * CELL + CELL / 2), RAMP[n], font=font, anchor='mm', fill=tuple(int(min(255, v * up)) for v in c))
    a = np.asarray(out).astype(float)
    y, x = np.mgrid[0:H, 0:W]
    ease = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))
    k = ease((x - 560) / 260) * (1 - ease((y - 440) / 190))
    return Image.fromarray((rgb(PAGE) + (a - rgb(PAGE)) * k[..., None]).astype('uint8'))


if __name__ == '__main__':
    pic = scene()
    pic.save('scene.png')
    digits(pic, ImageFont.truetype(sys.argv[1], int(CELL * 1.22))).quantize(256, dither=Image.Dither.NONE).save('field.png', optimize=True)
