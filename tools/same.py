"""Are two sets of pictures the same? same.py <dir a> <dir b>; reports the worst single pixel, on a 0-255 scale."""
import sys, os
from PIL import Image
import numpy as np
bad = 0
for n in sorted(os.listdir(sys.argv[2])):
    if not n.endswith('.png'): continue
    a, b = (np.asarray(Image.open(f'{d}/{n}').convert('RGB'), int) for d in sys.argv[1:3]); d = np.abs(a - b).max(2)
    bad = max(bad, d.max()); print(f'{n[:-4]:8} worst pixel off by {d.max():3}   pixels changed {(d > 0).mean() * 100:7.4f}%   by more than 1: {(d > 1).mean() * 100:7.4f}%')
print('IDENTICAL' if bad == 0 else f'worst {bad}')
