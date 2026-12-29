"""Draws icon.ico: the cheese wheel with mouse ears."""
import math, pathlib
from PIL import Image, ImageDraw
S = 1024; navy, gold, light, deep, pink, fur = '#14264a', '#ffc63d', '#ffdf86', '#d8921a', '#f59a86', '#f3efe9'
im = Image.new('RGBA', (S, S)); d = ImageDraw.Draw(im); dot = lambda x, y, r, c: d.ellipse((x - r, y - r, x + r, y + r), fill=c)
for x in (262, 762):
    dot(x, 236, 206, navy); dot(x, 236, 168, fur); dot(x, 246, 116, pink)
dot(512, 610, 404, navy); dot(512, 610, 362, deep); dot(512, 596, 344, gold); dot(512, 596, 268, light); dot(512, 602, 262, gold)
for x, y, r in [(402, 492, 62), (640, 540, 44), (470, 706, 48), (644, 716, 70), (330, 640, 34), (536, 588, 26)]:
    dot(x, y, r, deep); dot(x + r * .1, y + r * .16, r * .82, '#e9a62a')
im.save(pathlib.Path(__file__).with_name('icon.ico'), sizes=[(n, n) for n in (16, 20, 24, 32, 40, 48, 64, 128, 256)]); im.resize((256, 256), Image.LANCZOS).save(pathlib.Path(__file__).resolve().parents[2] / 'ref' / 'icon.png')
