"""Draws assets/ram.png, the RAM stick in the Overview's first number. Needs Pillow: python scripts/ram.py, then move ram.png into assets."""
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
    # light across the metal, from the top left
    shine = Image.new('L', im.size, 0)
    ImageDraw.Draw(shine).polygon([(96 * K, 0), (150 * K, 0), (118 * K, 70 * K), (64 * K, 70 * K)], fill=46)
    shine = shine.filter(ImageFilter.GaussianBlur(7 * K))
    im.paste(Image.new('RGBA', im.size, '#ffffff'), mask=Image.composite(shine, Image.new('L', im.size, 0), im.getchannel('A')))
    return im


back, front = stick(), stick()
out = Image.new('RGBA', (340 * K, 200 * K), (0, 0, 0, 0))
for im, angle, at, dim in [(back, 15, (40, 6), .6), (front, -9, (18, 62), 1)]:
    r = im.rotate(angle, Image.BICUBIC, expand=True)
    shadow = Image.new('RGBA', r.size, (0, 0, 0, 0))
    shadow.putalpha(r.getchannel('A').point(lambda v: v * .55))
    out.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(6 * K)), (at[0] * K, (at[1] + 5) * K))
    px = r.convert('RGB').point(lambda v: v * dim)
    px.putalpha(r.getchannel('A'))
    out.alpha_composite(px, (at[0] * K, at[1] * K))
out.resize((510, 300), Image.LANCZOS).save('ram.png', optimize=True)
