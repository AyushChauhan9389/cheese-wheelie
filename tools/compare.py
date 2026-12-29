"""Side-by-side of web and Rust pictures with their difference. compare.py <web dir> <rust dir> <out.png>"""
import sys, os
from PIL import Image, ImageChops
import numpy as np
a, b, out = sys.argv[1:4]; names = [n[:-4] for n in sorted(os.listdir(b)) if n.endswith('.png')]; W, H = 640, 360
sheet = Image.new('RGB', (W * 3, H * len(names)))
for i, n in enumerate(names):
    x, y = (Image.open(f'{d}/{n}.png').convert('RGB') for d in (a, b)); d = ImageChops.difference(x, y); f = np.asarray(d, float)
    m = lambda im: np.asarray(im, float).mean((0, 1)).round(1).tolist()
    print(f'{n:8} mean difference {f.mean():5.2f} / 255   over 16: {(f.max(2) > 16).mean() * 100:5.1f}%   web {m(x)} rust {m(y)}')
    for k, im in enumerate((x, y, d.point(lambda v: min(255, v * 4)))): sheet.paste(im.resize((W, H), Image.LANCZOS), (W * k, H * i))
sheet.save(out)
