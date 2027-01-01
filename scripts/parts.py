"""Draws the PC parts in the Overview's numbers (assets/ram, cpu, case, brush, gpu, screen .png), all in the same metal and light.
Needs Pillow: python scripts/parts.py"""
import math
import os
from PIL import Image, ImageDraw, ImageFilter

K = 4
W, H = 300, 104


def stick():
    im = Image.new('RGBA', (W * K, H * K), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    box = lambda x, y, w, h, c, r=0: d.rounded_rectangle([x * K, y * K, (x + w) * K, (y + h) * K], r * K, fill=c)
    box(0, 6, 300, 90, '#17181d', 5)                       # the board
    for x in range(8, 292, 7):                              # its contacts, with the notch
        if not 150 < x < 166:
            box(x, 84, 5, 12, '#b9b2a4', 1)
    box(154, 84, 9, 14, (0, 0, 0, 0))
    d.polygon([(0, 14 * K), (12 * K, 0), (288 * K, 0), (300 * K, 14 * K), (300 * K, 70 * K), (0, 70 * K)], fill='#2b2d34')   # the metal cover
    d.polygon([(0, 14 * K), (12 * K, 0), (288 * K, 0), (300 * K, 14 * K), (300 * K, 17 * K), (0, 17 * K)], fill='#4b4e58')
    for i in range(5):                                      # cuts in the cover
        x = 176 + i * 22
        d.polygon([(x * K, 60 * K), ((x + 18) * K, 26 * K), ((x + 27) * K, 26 * K), ((x + 9) * K, 60 * K)], fill='#1d1e24')
    box(16, 28, 74, 30, '#1d1e24', 4)
    box(24, 37, 40, 4, '#8a8c98', 2)
    box(24, 46, 26, 3, '#5b5d68', 1)
    return shine(im, [(96, 0), (150, 0), (118, 70), (64, 70)])


def blank(w, h):
    im = Image.new('RGBA', (w * K, h * K), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    box = lambda x, y, w, h, c, r=0, **o: d.rounded_rectangle([x * K, y * K, (x + w) * K, (y + h) * K], r * K, fill=c, **o)
    disc = lambda x, y, r, c, **o: d.ellipse([(x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K], fill=c, **o)
    poly = lambda pts, c: d.polygon([(x * K, y * K) for x, y in pts], fill=c)
    return im, box, disc, poly


def shine(im, pts, light=46):
    """Light across the metal, from the top left."""
    m = Image.new('L', im.size, 0)
    ImageDraw.Draw(m).polygon([(x * K, y * K) for x, y in pts], fill=light)
    m = m.filter(ImageFilter.GaussianBlur(7 * K))
    im.paste(Image.new('RGBA', im.size, '#ffffff'), mask=Image.composite(m, Image.new('L', im.size, 0), im.getchannel('A')))
    return im


def fan(disc, poly, x, y, r):
    disc(x, y, r, '#0f1014')
    disc(x, y, r - 2, '#1d1e24')
    for i in range(9):
        a = i * math.tau / 9
        at = lambda k, t: (x + math.cos(a + t) * r * k, y + math.sin(a + t) * r * k)
        poly([at(.25, 0), at(.6, .1), at(.9, .42), at(.88, .82), at(.55, .5), at(.25, .5)], '#3a3c45')
    disc(x, y, r * .3, '#4b4e58')
    disc(x, y, r * .2, '#2b2d34')


def scene(name, parts):
    """Each part: its picture, how far it's turned, where it goes, how bright it is. Later ones lie on top."""
    out = Image.new('RGBA', (340 * K, 200 * K), (0, 0, 0, 0))
    for im, angle, at, dim in parts:
        r = im.rotate(angle, Image.BICUBIC, expand=True)
        pad = Image.new('RGBA', (r.width + 40 * K, r.height + 40 * K), (0, 0, 0, 0))   # room for the shadow to fade out
        pad.paste(r, (20 * K, 20 * K))
        shadow = Image.new('RGBA', pad.size, (0, 0, 0, 0))
        shadow.putalpha(pad.getchannel('A').point(lambda v: v * .55))
        px = pad.convert('RGB').point(lambda v: v * dim)
        px.putalpha(pad.getchannel('A'))
        for layer, down in [(shadow.filter(ImageFilter.GaussianBlur(6 * K)), 5), (px, 0)]:
            whole = Image.new('RGBA', out.size, (0, 0, 0, 0))
            whole.paste(layer, ((at[0] - 20) * K, (at[1] - 20 + down) * K))
            out.alpha_composite(whole)
    out.resize((510, 300), Image.LANCZOS).save(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'assets', name + '.png'), optimize=True)


def chip():
    im, box, disc, poly = blank(170, 178)
    box(0, 8, 170, 170, '#0c0d10', 7)                       # the board's edge, under its face
    box(0, 0, 170, 170, '#24262d', 7)
    for i in range(17):                                     # contacts along all four sides
        a = 14 + i * 8.5
        for x, y, w, h in [(a, 5, 5, 9), (a, 156, 5, 9), (5, a, 9, 5), (156, a, 9, 5)]:
            box(x, y, w, h, '#b9b2a4', 1)
    box(22, 25, 126, 126, '#17181d', 9)
    box(22, 20, 126, 126, '#6b6e7a', 9)                     # the metal lid, its bright rim and its face
    box(24, 23, 122, 123, '#4b4e58', 8)
    box(34, 33, 102, 102, '#3f424b', 5)
    box(46, 47, 52, 7, '#a9abb6', 3)
    box(46, 61, 34, 5, '#7b7d89', 2)
    box(46, 108, 62, 4, '#5f626d', 2)
    box(46, 117, 44, 4, '#5f626d', 2)
    poly([(7, 163), (7, 150), (20, 163)], '#d9d2c2')        # the corner mark
    return shine(im, [(90, 0), (150, 0), (70, 178), (10, 178)], 60)


def case():
    im, box, disc, poly = blank(230, 236)
    poly([(0, 22), (60, 0), (60, 226), (0, 206)], '#24262d')            # the front, turned away
    poly([(0, 22), (60, 0), (60, 4), (0, 26)], '#4b4e58')
    for i in range(12):                                                 # its air slots
        y = 46 + i * 12
        poly([(12, y - (i < 6) * 2), (48, y - 6 + i), (48, y - 1 + i), (12, y + 4)], '#121317')
    box(60, 0, 168, 226, '#2b2d34', 4)                                  # the side, with its window
    box(60, 0, 168, 4, '#5b5e69', 2)
    box(72, 14, 144, 158, '#0b0c0f', 5)
    box(72, 182, 144, 32, '#22242a', 4)
    box(84, 194, 40, 4, '#8a8c98', 2)
    box(84, 202, 24, 3, '#5b5d68', 1)
    box(80, 22, 128, 142, '#16171b', 3)
    fan(disc, poly, 190, 44, 17)                                        # behind the glass: a fan, the cooler, RAM, the graphics card
    fan(disc, poly, 128, 58, 27)
    for x in (163, 170):
        box(x, 34, 4, 52, '#7b7d89', 1)
    box(82, 104, 108, 27, '#3a3c45', 4)
    box(82, 104, 108, 3, '#6b6e7a', 1)
    fan(disc, poly, 108, 118, 11)
    fan(disc, poly, 144, 118, 11)
    box(170, 114, 14, 4, '#b9b2a4', 1)
    for x in (68, 200):
        box(x, 226, 20, 7, '#17181d', 2)
    return shine(im, [(130, 0), (180, 0), (110, 236), (60, 236)], 38)


def brush():
    im, box, disc, poly = blank(110, 262)
    box(42, 0, 26, 132, '#2b2d34', 13)                      # the handle
    box(42, 6, 7, 118, '#4b4e58', 3)
    disc(55, 18, 6, '#0c0d10')
    poly([(42, 118), (68, 118), (96, 152), (14, 152)], '#2b2d34')
    poly([(42, 118), (49, 118), (26, 152), (14, 152)], '#4b4e58')
    box(8, 150, 94, 24, '#6b6e7a', 4)                       # the metal band
    box(8, 154, 94, 20, '#4b4e58', 3)
    box(8, 162, 94, 3, '#2b2d34')
    for i in range(19):                                     # bristles, fanning out a little, in two tones
        x, lean = 10 + i * 5, (i - 9) * .9
        end = 240 + (i * 7 % 5) * 3
        poly([(x, 174), (x + 4.4, 174), (x + 4.6 + lean, end), (x - .4 + lean, end)], '#b9b2a4' if i % 2 else '#948d80')
    return shine(im, [(30, 100), (64, 100), (50, 262), (10, 262)], 40)


def card():
    im, box, disc, poly = blank(320, 142)
    box(6, 6, 314, 118, '#17181d', 5)                       # the board and its contacts
    for x in range(70, 200, 7):
        box(x, 122, 5, 12, '#b9b2a4', 1)
    poly([(10, 12), (22, 0), (308, 0), (320, 12), (320, 104), (306, 118), (24, 118), (10, 104)], '#2b2d34')
    poly([(10, 12), (22, 0), (308, 0), (320, 12), (320, 15), (10, 15)], '#4b4e58')
    box(0, 2, 8, 134, '#7b7d89', 2)                         # the bracket
    poly([(142, 15), (188, 15), (176, 118), (154, 118)], '#1d1e24')
    box(156, 28, 18, 4, '#8a8c98', 2)
    box(156, 36, 12, 3, '#5b5d68', 1)
    fan(disc, poly, 80, 62, 48)
    fan(disc, poly, 250, 62, 48)
    return shine(im, [(110, 0), (170, 0), (130, 118), (70, 118)])


def screen():
    im, box, disc, poly = blank(260, 200)
    poly([(108, 150), (152, 150), (160, 188), (100, 188)], '#24262d')       # the stand
    box(72, 184, 116, 9, '#4b4e58', 4)
    box(0, 0, 260, 156, '#2b2d34', 8)
    box(0, 0, 260, 5, '#5b5e69', 3)
    box(8, 9, 244, 132, '#0b0c0f', 4)
    for x, y in [(16, 17), (134, 17), (16, 78), (134, 78)]:                 # four alts on it
        box(x, y, 110, 54, '#24262d', 3)
        box(x, y, 110, 9, '#4b4e58', 3)
        box(x + 6, y + 18, 40, 4, '#8a8c98', 2)
        box(x + 6, y + 27, 26, 3, '#5b5d68', 1)
    box(120, 147, 20, 3, '#b9b2a4', 1)
    return shine(im, [(120, 0), (190, 0), (110, 160), (40, 160)], 40)


scene('ram', [(stick(), 15, (40, 6), .6), (stick(), -9, (18, 62), 1)])
scene('cpu', [(chip(), 24, (178, -34), .5), (chip(), -14, (72, 22), 1)])
scene('case', [(case(), 0, (92, 14), 1)])
scene('brush', [(brush(), -38, (62, 2), 1)])
scene('gpu', [(card(), -9, (58, 26), 1)])
scene('screen', [(screen(), -7, (52, 8), 1)])
