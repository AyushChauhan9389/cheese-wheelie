"""Puts pictures on one sheet: sheet.py <out.png> <columns> <picture>..."""
import sys
from PIL import Image
f, n = [Image.open(p).convert('RGB') for p in sys.argv[3:]], int(sys.argv[2]); w, h = f[0].size; sheet = Image.new('RGB', (w * n, h * -(-len(f) // n)))
for i, p in enumerate(f): sheet.paste(p, (i % n * w, i // n * h))
sheet.save(sys.argv[1])
