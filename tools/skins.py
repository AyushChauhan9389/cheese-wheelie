"""Makes the wheel skins from the pictures in a folder: python tools/skins.py <folder> [names]. Needs numpy, pillow and scipy.
Each skin is a grid of angle by profile, with colour, roughness, metal (or glow) and depth; the depth becomes both shape and normals. Loose parts such as sprinkles and gears are
meshes of their own, coloured from a row of tiles below the grid's picture."""
import base64, glob, json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter, map_coordinates

DRAFT = int(os.environ.get('DRAFT', 1)) # 2 for half size
R, HW, W, H, T = 0.55, 0.17, 3072 // DRAFT, 1344 // DRAFT, 192 // DRAFT
OUT = os.path.join(os.path.dirname(__file__), '..', 'assets', 'skins')
TH, SV = np.meshgrid((np.arange(W) + .5) / W * 2 * np.pi, (np.arange(H) + .5) / H)
sm = lambda a, b, x: (lambda t: t * t * (3 - 2 * t))(np.clip((x - a) / (b - a), 0, 1))
def mix(a, b, k):
    if np.ndim(k) == 2 and {np.ndim(a), np.ndim(b)} & {1, 3}: k = k[..., None] # colours
    return a * (1 - k) + b * k
rgb = lambda *c: np.array(c, float)
blur = lambda a, s: gaussian_filter(a, (s, s) + (0,) * (a.ndim - 2), mode=('nearest', 'wrap') + ('nearest',) * (a.ndim - 2))

DICE = np.random.default_rng(1).random((64, 64, 64), np.float32) * 2 - 1
def noise(p, f, seed=0, octaves=4):
    """Smooth noise in space, so that it has no seams or poles. About -1 to 1."""
    out = 0
    for o in range(octaves):
        q = np.moveaxis(p, -1, 0).astype(np.float32) * f * 2 ** o + seed * 17.3 + o * 5.1; i = np.floor(q); t = q - i; out = out + map_coordinates(DICE, i % 64 + t * t * (3 - 2 * t), order=1, mode='grid-wrap') / 2 ** o
    return out / 1.4

def profile(pts, rounds=0.0):
    """The cross-section from the left hub over the rim to the right hub, or a closed ring: x and radius for every row."""
    p = np.array(pts, float); v = p[:, 2]; s = (np.arange(4001)) / 4000
    x, r = np.interp(s, v, p[:, 0]), np.interp(s, v, p[:, 1])
    if rounds: x, r = (gaussian_filter(a, rounds * 4000, mode='nearest') for a in (x, r))
    return lambda q: (np.interp(q, s, x), np.interp(q, s, r))
SOLID = profile([(-HW, 0, 0), (-HW, R, .36), (HW, R, .64), (HW, 0, 1)], .010)
FACE = lambda: (np.where(SV < .5, SV / .36, (1 - SV) / .36), SV < .36, SV > .64)

# --- from the pictures. Ellipse of the face at 700 px: centre, half sizes, and where the axis comes out
FACES = {0: ((391, 355), (170, 219), (405, 352)), 1: ((296, 353), (217, 285), (276, 353)), 2: ((292, 337), (207, 291), (269, 334)), 3: ((333, 357), (163, 206), (340, 352))}
def face_map(k):
    (cx, cy), (a, b), c = FACES[k]; q = 2048 / 700; A = np.array([[a * q, 0, cx * q], [0, b * q, cy * q], [0, 0, 1.]]); x, y = (np.linalg.inv(A) @ [c[0] * q, c[1] * q, 1])[:2]; r = np.hypot(x, y); g = 1 / np.sqrt(1 - r * r); n = np.array([x, y]) / r
    B = np.eye(3); B[:2, :2] += (g - 1) * np.outer(n, n); B[:2, 2] = B[2, :2] = g * r * n; B[2, 2] = g; return A @ B
def photo(im, u, v): return np.stack([map_coordinates(im[..., c], [v, u], order=1, mode='nearest') for c in range(3)], -1)
def on_face(im, k, x, y): p = np.einsum('ij,j...->i...', face_map(k), np.stack([x, y, np.ones_like(x)])); return photo(im, p[0] / p[2], p[1] / p[2])
lum = lambda c: c @ rgb(.3, .59, .11)

def paw(x, y):
    """A paw in a ring, about one across: how much of it is there."""
    e = lambda cx, cy, a, b: 1 - sm(.85, 1.1, np.hypot((x - cx) / a, (y - cy) / b)); r = np.hypot(x, y)
    pad = np.maximum(e(0, .27, .30, .22), e(0, .16, .20, .20)); toes = [e(-.40, -.05, .12, .17), e(-.15, -.33, .13, .19), e(.15, -.33, .13, .19), e(.40, -.05, .12, .17)]
    return np.maximum.reduce([pad, *toes, sm(.80, .84, r) * (1 - sm(.94, .98, r))])

# --- loose parts
class Parts:
    """Solid pieces. A frame is an origin and three directions, the last one pointing away from the wheel."""
    def __init__(self): self.v, self.n, self.uv, self.i, self.at, self.rng = [], [], [], [], 0, np.random.default_rng(3)
    def add(self, v, n, uv, idx, tile):
        n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-9); w = np.cross(v[idx[:, 1]] - v[idx[:, 0]], v[idx[:, 2]] - v[idx[:, 0]]); idx = idx[np.linalg.norm(w, axis=-1) > 1e-13]; w = np.cross(v[idx[:, 1]] - v[idx[:, 0]], v[idx[:, 2]] - v[idx[:, 0]]); turn = (w * n[idx].sum(1)).sum(-1) < 0; idx[turn] = idx[turn][:, [0, 2, 1]]
        uv = np.clip(uv, .06, .94); self.v.append(v); self.n.append(n); self.uv.append(np.stack([(tile + uv[:, 0]) * T / W, (H + uv[:, 1] * T) / (H + T)], -1)); self.i.append(idx + self.at); self.at += len(v)
    def shell(self, rows, frame, tile, size=.12, flat=False, closed=True, up=False):
        """Skin over rings of points (rows x points x 3) in a frame. `flat` gives every face its own direction, for crisp edges."""
        o, ex, ey, ez = frame; rows = np.asarray(rows, float); m = rows.shape[1]; off = self.rng.random(2) * .5 + .25
        def put(a, b, na=None, nb=None):
            nxt = np.roll(np.arange(m), -1); k = np.arange(m if closed else m - 1)
            if na is None: q = np.concatenate([a[k], a[nxt[k]], b[nxt[k]], b[k]]); f = np.cross(a[nxt[k]] - a[k] + b[nxt[k]] - b[k], b[k] - a[k] + b[nxt[k]] - a[nxt[k]]); n = np.tile(f, (4, 1)); c = len(k); idx = np.concatenate([np.stack([np.arange(c), np.arange(c) + c, np.arange(c) + 2 * c], -1), np.stack([np.arange(c), np.arange(c) + 2 * c, np.arange(c) + 3 * c], -1)])
            else: q = np.concatenate([a, b]); n = np.concatenate([na, nb]); idx = np.concatenate([np.stack([k, nxt[k], nxt[k] + m], -1), np.stack([k, nxt[k] + m, k + m], -1)])
            mid = rows.mean((0, 1)); out = (q - mid); s = np.where((n * out).sum(-1, keepdims=True) < 0, -1, 1) if na is None else 1; n = n * s; uv = q[:, :2] / size + off + q[:, 2:3] / size * .6
            self.add(o + q[:, :1] * ex + q[:, 1:2] * ey + q[:, 2:3] * ez, n[:, :1] * ex + n[:, 1:2] * ey + n[:, 2:3] * ez, uv, idx, tile)
        if flat:
            for a, b in zip(rows[:-1], rows[1:]): put(a, b)
        else:
            du = np.roll(rows, -1, 1) - np.roll(rows, 1, 1); dv = np.gradient(rows, axis=0); n = np.cross(du, dv); tiny = np.linalg.norm(n, axis=-1, keepdims=True) < 1e-12; n = np.where(tiny, [0, 0, 1.], n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-12)); mid = rows.mean((0, 1))
            if (n[..., 2].sum() if up else (n * (rows - mid)).sum()) < 0: n = -n
            for j in range(len(rows) - 1): put(rows[j], rows[j + 1], n[j], n[j + 1])
    def plate(self, out, high, bevel, frame, tile, low=0.0, hole=None, size=.12):
        """An outline raised to a height, with a sloping edge; `hole` is the radius of a round hole in the middle."""
        out = np.asarray(out, float); r = np.linalg.norm(out, axis=-1, keepdims=True); inn = out * np.maximum(1 - bevel / np.maximum(r, 1e-9), .3); at = lambda q, z: np.concatenate([q, np.full((len(q), 1), z)], -1); mid = out / np.maximum(r, 1e-9) * hole if hole else out * 0
        rows = [at(out, low), at(out, high - bevel), at(inn, high), at(mid, high)] + ([at(mid, low)] if hole else [])
        o, ex, ey, ez = frame; before = len(self.n); self.shell(rows[:3], frame, tile, size, flat=True)
        for a, b, d in [(rows[2], rows[3], [0, 0, 1.])] + ([(rows[3], rows[4], None)] if hole else []):
            m = len(a); k = np.arange(m); nx = np.roll(k, -1); q = np.concatenate([a, b]); n = np.tile(np.array([0, 0, 1.]), (2 * m, 1)) if d is not None else np.concatenate([-a * [1, 1, 0], -b * [1, 1, 0]]); idx = np.concatenate([np.stack([k, nx, nx + m], -1), np.stack([k, nx + m, k + m], -1)]); self.add(o + q[:, :1] * ex + q[:, 1:2] * ey + q[:, 2:3] * ez, n[:, :1] * ex + n[:, 1:2] * ey + n[:, 2:3] * ez, q[:, :2] / size + .5, idx, tile)
    def turned(self, prof, frame, tile, seg=20, flat=False, size=.12): a = np.arange(seg) / seg * 2 * np.pi; self.shell([np.stack([r * np.cos(a), r * np.sin(a), a * 0 + z], -1) for r, z in prof], frame, tile, size, flat)
    def dome(self, r, h, frame, tile, seg=12): self.turned([(r, 0)] + [(r * np.cos(t), h * np.sin(t)) for t in np.linspace(.15, np.pi / 2, 5)], frame, tile, seg)
    def bolt(self, r, h, frame, tile, tile2): self.turned([(r * 1.5, 0), (r * 1.5, h * .25), (r * 1.4, h * .35)], frame, tile2, 18); a = np.arange(6) / 6 * 2 * np.pi + self.rng.random(); self.plate(np.stack([np.cos(a), np.sin(a)], -1) * r * 1.15, h, r * .22, frame, tile, h * .3)
def cog(r, teeth, deep=.17):
    a = []; q = []
    for t in range(teeth): 
        for f, k in ((-.30, 1 - deep), (-.17, 1.0), (.17, 1.0), (.30, 1 - deep)): a.append((t + f) / teeth * 2 * np.pi); q.append(k * r)
    a, q = np.array(a), np.array(q); return np.stack([np.cos(a) * q, np.sin(a) * q], -1)
def rect(a, b, round_=.004): return np.array([(x * (a - e), y * (b - f)) for x, y, e, f in [(1, -1, 0, round_), (1, 1, 0, round_), (1, 1, round_, 0), (-1, 1, round_, 0), (-1, 1, 0, round_), (-1, -1, 0, round_), (-1, -1, round_, 0), (1, -1, round_, 0)]])
X_ = np.array([1., 0, 0])
def on_tread(t, x, r, spin=0.0): n, u = np.array([0, np.cos(t), np.sin(t)]), np.array([0, -np.sin(t), np.cos(t)]); c, s = np.cos(spin), np.sin(spin); return (n * r + X_ * x, X_ * c + u * s, u * c - X_ * s, n)
def on_side(y, z, x, spin=0.0): n = X_ * np.sign(x); a = np.array([0, np.cos(spin), np.sin(spin)]); return (np.array([x, y, z]), a, np.cross(n, a), n)
def tile2(f, seed): # noise that a flat tile is painted from
    a = np.linspace(0, 1, T); y, x = np.meshgrid(a, a, indexing='ij'); return noise(np.stack([x, y, x * 0 + seed], -1), f, seed, 4), x, y
def plain(c, rough, last, seed=1, f=7, vary=.15): n, _, _ = tile2(f, seed); return rgb(*c) * (1 + vary * n)[..., None], np.full((T, T), rough) + .06 * n, np.full((T, T), float(last))
def around(text, size, squeeze=1.0):
    """Lettering round the tread, as a mask over angle and x from -1 to 1."""
    h = 256; w = int(2 * np.pi * R / (2 * HW) * h); im = Image.new('L', (w, h)); font = ImageFont.truetype(os.path.join(os.path.dirname(__file__), '..', 'assets', 'fonts', 'sansitaone-SansitaOne.ttf'), int(h * size)); d = ImageDraw.Draw(im); half = w // 2
    for k in (0, 1): d.text((k * half + half // 2, h // 2), text, 255, font, anchor='mm')
    a = np.roll(np.asarray(im) / 255., half // 2, 1); return lambda t, x: map_coordinates(a, [(np.clip(-x, -1, 1) * .5 + .5) * (h - 1), ((t / 2 / np.pi) % 1) * (w - 1)], order=1, mode='nearest')

def cheese(im, k, base, rim_look, strap_of, hole, seed, stamp):
    """Both faces and the strap from the picture; a rim with its own holes, rind and lettering."""
    rad, left, right = FACE(); x, r = SOLID(SV[:, 0]); y, z = -np.cos(TH), np.sin(TH); flip = np.where(SV < .5, -1, 1); f = np.minimum(rad, .985); a = on_face(im, k, -z * f * flip, y * f); P = np.stack([np.broadcast_to(x[:, None], TH.shape), r[:, None] * np.cos(TH), r[:, None] * np.sin(TH)], -1)
    across = P[..., 0] / R; c = TH % np.pi - np.pi / 2; strip = on_face(im, k, across, c); rim, d = rim_look(P); on = strap_of(strip, c, across); out = blur((~left & ~right).astype(float), 2.5); rng = np.random.default_rng(seed); cup = 0 * out
    for _ in range(400): # bubbles that the rind was cut through
        t, q, s = rng.random() * 2 * np.pi, (rng.random() - .5) * 2 * HW * .86, .008 + .030 * rng.random() ** 2.2
        if abs(np.cos(t)) * 9 < 2.2 + s * 40 or hole == 0 or cup.sum() > out.sum() * .055: continue
        g = np.ix_(np.arange(int(H * .33), int(H * .67)), (np.arange(-W // 40, W // 40) + int(t / 2 / np.pi * W)) % W); e = np.hypot((TH[g] - t + np.pi) % (2 * np.pi) * R - np.pi * R, P[g][..., 0] - q)
        if (cup[g] * (e < s * 1.9)).max() > 0: continue
        cup[g] = np.maximum(cup[g], np.sqrt(np.maximum(1 - (e / s) ** 2, 0)) * s / .038)
    cup = cup * out; rim = mix(rim, rgb(.93, .74, .38) * (1 - .28 * cup)[..., None], sm(.02, .12, cup)); word = around(*stamp[:2])(TH, P[..., 0] / HW) * out * (1 - on) * (1 - sm(.01, .05, cup)); word = word * sm(-1.0, -.1, noise(P, 26, 11, 3)); rim = mix(rim, rgb(*stamp[2]), word * .88)
    rim = mix(rim, strip, on); col = mix(a, rim, out); band = np.maximum(strap_of(a, y * f, z * f) * (1 - out), on * out); L = lum(col); soft = blur(L, 60); d = d * out * (1 - on) + (L / np.maximum(soft, .02) - 1) * .0035 * (1 - word) + .0075 * blur(band, 2.5) - .030 * cup - .0016 * word
    dark = blur(sm(.10, .24, base - L) * (1 - band) * (rad < .965) * (1 - out), 6); d = d - hole * sm(.15, .9, dark); return P, col, d + .0007 * noise(P, 40, 8, 3) * (1 - band), band, np.maximum(cup, dark * .7)

def emmental(im):
    def rim(P): n, m = noise(P, 7, 3), noise(P, 55, 4, 3); e = sm(.80, 1.0, np.abs(P[..., 0]) / HW); return mix(rgb(.90, .70, .36), rgb(.97, .82, .52), sm(-.6, .6, n)) * (1 + .05 * m - .10 * e)[..., None], .0012 * noise(P, 18, 2, 4)
    st = lambda c, y, x: np.maximum(sm(.10, .25, c[..., 0] - c[..., 1] * 1.15) * (np.abs(y) < .135), 1 - sm(.225, .25, np.hypot(x, y))); P, c, d, b, dark = cheese(im, 0, .70, rim, st, .034, 4, ('CHEESE WHEELIE', .30, (.62, .13, .08))); return P, warm(c, b), d, .40 + .32 * b, .85 * (1 - b) + .25 * dark, None
def warm(c, b): return mix(np.clip(c * rgb(1.06, 1.0, .82), 0, 1), c, b)
def gruyere(im):
    def rim(P):
        u = np.arctan2(P[..., 2], P[..., 1]) * R; w = np.sin((u + P[..., 0]) * 300) * np.sin((u - P[..., 0]) * 300); n = noise(P, 6, 6); return mix(rgb(.66, .43, .20), rgb(.88, .66, .36), sm(-.7, .7, n + .5 * w)) * (1 + .06 * noise(P, 50, 8, 3))[..., None], .0022 * w + .0012 * noise(P, 14, 3)
    st = lambda c, y, x: 1 - sm(.185, .20, np.abs(y + .005)); P, c, d, b, dark = cheese(im, 1, .74, rim, st, .030, 9, ('GRAND CRU', .36, (.30, .13, .05))); return P, warm(c, b), d, .46 - .10 * b, .75 * (1 - b) + .25 * dark, None

def wax(im):
    rad, left, right = FACE(); x, r = SOLID(SV[:, 0]); y, z = -np.cos(TH), np.sin(TH); flip = np.where(SV < .5, -1, 1); P = np.stack([np.broadcast_to(x[:, None], TH.shape), r[:, None] * np.cos(TH), r[:, None] * np.sin(TH)], -1); c = TH % np.pi - np.pi / 2; across = P[..., 0] / R; out = blur((~left & ~right).astype(float), 2.5)
    st = lambda y: 1 - sm(.225, .240, np.abs(y)); f = np.minimum(rad, .985); face, strip = on_face(im, 2, -z * f * flip, y * f), on_face(im, 2, across, c); wob = .006 * noise(P, 22, 5); b = mix(st(y * f + wob), st(c + wob), out); linen = mix(face, strip, out); g = lum(linen); linen = np.clip(g, .55, 1)[..., None] * rgb(1.0, .94, .80) * (1 + .05 * np.sin(P @ rgb(900, 0, 0)) * np.sin(np.where(out > .5, TH * R, y * r[:, None]) * 900))[..., None]
    big, mid, small = noise(P, 4.5, 2, 3), noise(P, 13, 9, 3), noise(P, 60, 4, 2); red = mix(rgb(.47, .012, .018), rgb(.68, .036, .028), sm(-.9, .9, big + .4 * mid)); edge = np.minimum(np.abs(np.abs(P[..., 0]) - HW), HW) * 0 + np.hypot(np.abs(P[..., 0]) - HW, r[:, None] - R)
    chip = sm(-.004, .004, .030 + .040 * noise(P, 9, 7, 4) - edge) * (1 - sm(.2, .6, b)); curd = mix(rgb(.95, .60, .12), rgb(.99, .78, .30), sm(-.6, .6, mid)) * (1 + .10 * small)[..., None]; lip = np.clip(1 - np.abs(.036 + .040 * noise(P, 9, 7, 4) - edge + .010) / .010, 0, 1)
    col = mix(mix(red, curd, chip), linen, b); d = (.0042 * mid + .008 * big) * (1 - chip) - .011 * chip + .0022 * small * chip + .0035 * lip * (1 - b); s = blur(g, 1.2) / np.maximum(blur(g, 30), .05) - 1; d = d * (1 - b) + (.016 + .040 * np.clip(s, -.25, .25)) * b; return P, col, d, mix(mix(.27 + .03 * mid, .55 + 0 * mid, chip), .80 + 0 * mid, b), (.55 + .35 * chip) * (1 - b), None

def ring(r_in, width, power):
    """A closed ring: rounded box cross-section, starting in the middle of the inside."""
    a = SV * 2 * np.pi; mid, half = (R + r_in) / 2, (R - r_in) / 2; c, s = -np.cos(a), -np.sin(a); k = (np.abs(c) ** power + np.abs(s) ** power) ** (-1 / power); return s * k * width, mid + c * k * half
def scatter(P, N, ok, n, apart, seed, tries=9000):
    """Places on the surface, evenly by area and no closer together than `apart`."""
    rng = np.random.default_rng(seed); got = []; pts = np.zeros((0, 3)); size = np.hypot(P[..., 1], P[..., 2]); w = size[:, 0] * np.linalg.norm(np.gradient(P[:, 0], axis=0), axis=-1); cdf = np.cumsum(w) / w.sum()
    for _ in range(tries):
        i, j = min(int(np.searchsorted(cdf, rng.random())), H - 1), int(rng.random() * W)
        if ok[i, j] < .95 or (len(pts) and np.linalg.norm(pts - P[i, j], axis=-1).min() < apart): continue
        got.append((i, j)); pts = np.vstack([pts, P[i, j]])
        if len(got) >= n: break
    return got
def tangent(n, spin): a = np.cross(n, [0.31, 0.52, 0.79]); a /= np.linalg.norm(a); b = np.cross(n, a); return a * np.cos(spin) + b * np.sin(spin), b * np.cos(spin) - a * np.sin(spin)
def dim(ao, P, i, j, r): # a soft shadow under a loose part
    q = P[i, j]; k = max(int(r * 2.2 / .0016), 4); rows = np.arange(i - k, i + k) % H; cols = np.arange(j - k * 2, j + k * 2) % W; g = np.ix_(rows, cols); ao[g] = np.minimum(ao[g], .45 + .55 * sm(r * .7, r * 1.9, np.linalg.norm(P[g] - q, axis=-1)))

def donut(im):
    x, r = ring(.20, .172, 2.3); P = np.stack([x, r * np.cos(TH), r * np.sin(TH)], -1); N = normal_of(P, True)[0]; N = N * np.sign(((P - np.stack([0 * x, np.cos(TH), np.sin(TH)], -1) * .375) * N).sum()); n, fine = noise(P, 15, 3), noise(P, 75, 4, 3); pores = sm(.42, .62, noise(P, 48, 12, 2)); rng = np.random.default_rng(8)
    run = 0 * x # where the icing ran down over the edge
    for sx in (-1, 1):
        for t, l, w in zip(np.arange(15) / 15 * 2 * np.pi + rng.random(15) * .3, .015 + .055 * rng.random(15) ** 1.4, .055 + .05 * rng.random(15)): run = np.maximum(run, l * np.exp(-(((TH - t + np.pi) % (2 * np.pi) - np.pi) / w) ** 4) * (np.sign(x) == sx))
    line = .092 + .010 * noise(P, 9, 5, 2) - run; far = np.abs(x) - line; ice = sm(-.0015, .0015, far); thick = np.sqrt(np.clip(far / .016, 0, 1)); strap_far = .215 + .030 * noise(P, 11, 7, 2) - np.abs(np.cos(TH)); strap = sm(-.004, .004, strap_far); sthick = np.sqrt(np.clip(strap_far / .05, 0, 1))
    fried = mix(rgb(.60, .28, .075), rgb(.86, .52, .20), sm(-.7, .8, n)); pale = mix(rgb(.93, .74, .42), rgb(.98, .85, .58), sm(-.5, .5, n)); dough = mix(fried, pale, 1 - sm(.010, .040, np.abs(x + .010 * n))) * (1 + .09 * fine - .22 * pores)[..., None]
    pink = mix(rgb(.94, .40, .58), rgb(.99, .60, .73), sm(-.8, .8, noise(P, 6, 6))); choc = mix(rgb(.19, .075, .030), rgb(.31, .135, .065), sm(-.7, .8, noise(P, 8, 2))); col = mix(mix(dough, pink, ice), choc, strap); d = .012 * thick * ice + .0016 * noise(P, 7, 9, 2) * ice + (.0014 * fine - .0035 * pores) * (1 - ice); d = d * (1 - strap) + strap * (.012 * ice + .009 * sthick + .0025 * noise(P, 12, 10, 2))
    for t0 in (np.pi / 2, 3 * np.pi / 2):
        for sx in (0, -1, 1): # a paw on the tread and one on each side
            u = (TH - t0 + np.pi) % (2 * np.pi) - np.pi; A, B, on = (x / .088, u * r / .088, r > .45) if sx == 0 else ((r - .395) / .080, u * r / .080, (np.sign(x) == sx) & (np.abs(x) > .11)); m = paw(A, B) * on; disc = (1 - sm(.97, 1.0, np.hypot(A, B))) * on; col = mix(col, rgb(.44, .22, .12), m * .75); d = d + .0055 * m + .002 * disc
    parts = Parts(); ao = 1 - .45 * np.exp(-np.maximum(-far, 0) / .006) * (1 - ice) * (1 - strap); clear = np.ones_like(x) * (r > .215)
    for t0 in (np.pi / 2, 3 * np.pi / 2): u = (TH - t0 + np.pi) % (2 * np.pi) - np.pi; clear = clear * ((np.hypot(x, u * r) > .10) | (r < .45)) * (np.hypot(r - .395, u * r) > .092)
    for c, (i, j) in enumerate(scatter(P, N, blur(np.maximum(ice * (far > .012), strap), 1) * clear, 620, .0185, 5)):
        nn = N[i, j]; a, b = tangent(nn, rng.random() * np.pi); l, q = .0105, .0043; h = np.linspace(-1, 1, 8); prof = [(q * np.sqrt(max(1 - (max(abs(t) - .55, 0) / .45) ** 2, 0)), t * (l + q * .5)) for t in h]; o = P[i, j] + nn * (d[i, j] + q * .55)
        ang = np.arange(6) / 6 * 2 * np.pi; parts.shell([np.stack([rr * np.cos(ang), rr * np.sin(ang), 0 * ang + zz], -1) for rr, zz in prof], (o, nn, b, a), c % 7, .05); dim(ao, P, i, j, .008)
    tiles = [plain(c, .30, .35, s, 5, .05) for s, c in enumerate([(.88, .06, .07), (.99, .80, .08), (.08, .48, .92), (.12, .66, .22), (.98, .97, .95), (.45, .16, .74), (.99, .45, .08)])]; return P, col, d, mix(mix(.62 + .1 * fine, .17 + 0 * x, ice), .15 + 0 * x, strap), mix(.40 + 0 * x, .65 + 0 * x, ice) * (1 - strap), (parts, tiles, ao)

def pizza(im):
    x, r = ring(.40, .176, 5.0); r = r - .014 * sm(.47, .55, r); P = np.stack([x, r * np.cos(TH), r * np.sin(TH)], -1); N = normal_of(P, True)[0]; N = N * np.sign(((P - np.stack([0 * x, np.cos(TH), np.sin(TH)], -1) * .475) * N).sum()); n, fine, mid = noise(P, 9, 3), noise(P, 60, 4, 3), noise(P, 22, 5, 3); ax = np.abs(x); rng = np.random.default_rng(4)
    baked = sm(-.8, .9, n + .5 * mid + .5 * sm(.13, .17, ax) * (r > .5)); crust = mix(rgb(.93, .73, .44), rgb(.74, .40, .13), baked); crust = mix(crust, rgb(.30, .12, .04), sm(.50, .85, noise(P, 14, 8, 3)) * .85) * (1 + .10 * fine)[..., None]; crust = mix(crust, rgb(.97, .92, .82), sm(.35, .7, noise(P, 30, 21, 3)) * .30)
    inside = .128 + .014 * noise(P, 10, 6, 3) - ax; top = sm(-.004, .004, inside) * (r > .52); roll = np.exp(-((ax - .152) / .026) ** 2) * sm(.43, .50, r); blob = noise(P, 11, 31, 3); far = blob + .42; cheese_ = sm(-.03, .05, far) * sm(.004, .012, inside + .004 * mid) * top; dome = np.sqrt(np.clip(far / .8, 0, 1)); toast = sm(.32, .62, noise(P, 24, 41, 3) + .25 * blob)
    sauce = mix(rgb(.52, .045, .015), rgb(.78, .14, .035), sm(-.6, .7, mid)); melt = mix(rgb(.985, .90, .66), rgb(.96, .76, .38), sm(-.4, .7, noise(P, 7, 33))); melt = mix(melt, rgb(.66, .30, .075), toast * .85); col = mix(mix(crust, sauce, top), melt, cheese_); bub = np.maximum(noise(P, 19, 51, 2), 0) ** 2
    d = .017 * roll + (.004 * mid + .007 * noise(P, 13, 14, 2) + .0010 * fine) * (1 - top) - .003 * top + .010 * dome * cheese_ + .008 * bub * cheese_ + .0006 * fine; u = TH % np.pi - np.pi / 2; sf = .108 + .008 * noise(P, 16, 7, 2) - np.abs(u) * r; strap = sm(-.002, .002, sf) * (r > .5); st = np.sqrt(np.clip(sf / .02, 0, 1)); gloss = mix(rgb(.62, .035, .010), rgb(.80, .090, .022), sm(-.7, .7, noise(P, 9, 61))); A, B = x / .082, u * r / .082; m = paw(A, B) * strap; col = mix(col, gloss, strap); col = mix(col, rgb(.90, .55, .20), m * .9); d = d * (1 - strap) + strap * (.012 + .008 * st + .0015 * noise(P, 9, 62, 2)) + .006 * m
    parts = Parts(); ao = 1 - .35 * np.exp(-np.abs(inside) / .008) * (r > .5); zone = blur(top * (inside > .020) * (sf < -.036), 1); spots = scatter(P, N, zone, 30, .083, 6); rest = zone.copy()
    def place(i, j, up=0.0, tilt=.10): nn = N[i, j] + rng.normal(0, tilt, 3); nn /= np.linalg.norm(nn); a, b = tangent(nn, rng.random() * 6.3); return P[i, j] + N[i, j] * (d[i, j] + up), a, b, nn
    ang = np.arange(36) / 36 * 2 * np.pi
    for i, j in spots: # pepperoni, curled up at the edge
        q = .036 + .005 * rng.random(); w = 1 + .05 * np.sin(ang * 3 + rng.random() * 6) + .03 * np.sin(ang * 5 + rng.random() * 6); lift = 1 + .5 * np.sin(ang * 2 + rng.random() * 6); f = place(i, j, .001, .05); ringr = lambda k, z: np.stack([np.cos(ang) * q * k * w, np.sin(ang) * q * k * w, z * lift + 0 * ang], -1); rows = [ringr(.96, -.002), ringr(1.0, .008), ringr(.98, .0115), ringr(.93, .0112), ringr(.80, .0062), ringr(.45, .0040), ringr(0, .0036)]
        parts.shell(rows[:4], f, 1, .10); parts.shell(rows[3:], f, 0, .10, up=True); k = np.linalg.norm(P - P[i, j], axis=-1); rest = rest * (k > q + .012); ao = np.minimum(ao, .40 + .60 * sm(q * .92, q * 1.35, k))
    for i, j in scatter(P, N, rest, 22, .055, 7): # basil
        l, s = .030 + .008 * rng.random(), np.linspace(-1, 1, 15); wd = np.maximum(1 - np.abs(s) ** 2.2, 0) ** .75 * (1 - .25 * s) * .50; cr = np.linspace(-1, 1, 9); f = place(i, j, .005, .16); g = np.stack([np.stack([s_ * l + 0 * cr, cr * w_ * l, .004 + .010 * np.abs(cr) * w_ + .007 * s_ ** 2 + .0012 * np.sin(s_ * 16) * np.abs(cr)], -1) for s_, w_ in zip(s, wd)]); du, dv = np.gradient(g, axis=1), np.gradient(g, axis=0); nn = np.cross(du, dv); nn = nn * np.sign(nn[..., 2:].sum()); o, ex, ey, ez = f; to = lambda q: q[:, :1] * ex + q[:, 1:2] * ey + q[:, 2:3] * ez
        a_, b_ = np.meshgrid(np.arange(14), np.arange(8), indexing='ij'); k = (a_ * 9 + b_).ravel(); idx = np.concatenate([np.stack([k, k + 1, k + 10], -1), np.stack([k, k + 10, k + 9], -1)]); uv = np.stack([np.repeat(s, 9) * .42 + .5, np.tile(cr, 15) * np.repeat(wd, 9) * .84 + .5], -1); v = g.reshape(-1, 3); m_ = nn.reshape(-1, 3)
        for sgn, off in ((1, 0), (-1, -.0016)): parts.add(o + to(v + [0, 0, off]), to(m_ * sgn), uv, idx.copy(), 2)
        k = np.linalg.norm(P - P[i, j], axis=-1); rest = rest * (k > .034); ao = np.minimum(ao, .5 + .5 * sm(.018, .040, k))
    for i, j in scatter(P, N, rest, 24, .040, 9): # olives
        q, t = .0135, .0058; f = place(i, j, .004, .14); parts.shell([np.stack([np.cos(ang[::2]) * (q + t * np.cos(b)), np.sin(ang[::2]) * (q + t * np.cos(b)), 0 * ang[::2] + t * .85 * np.sin(b)], -1) for b in np.linspace(-.9, np.pi + .9, 9)], f, 3, .05); dim(ao, P, i, j, .017)
    t, a, b = tile2(9, 5); q = np.hypot(a - .5, b - .5) * 2; fat = sm(.18, .42, tile2(15, 9)[0]); pep = mix(mix(rgb(.52, .055, .035), rgb(.70, .12, .06), sm(-.5, .5, t)), rgb(.90, .46, .30), fat * .75); vein = np.abs(b - .5) * 2; ribs = np.abs(((a * 7 + vein * 1.8) % 1) - .5) * 2; leaf = mix(rgb(.045, .24, .035), rgb(.13, .42, .07), sm(-.6, .6, t)); leaf = mix(leaf, rgb(.42, .62, .24), np.maximum(1 - sm(.0, .045, vein), (1 - sm(0, .16, ribs)) * .55))
    tiles = [(pep, .28 + .10 * t, .30 + 0 * t), plain((.40, .035, .025), .30, .25, 6, 9, .3), (leaf, .36 + .05 * t, .55 + 0 * t), plain((.030, .026, .030), .16, 0, 8, 6, .3)]
    return P, col, d, mix(mix(mix(.68 + .08 * fine, .30 + 0 * x, top), .30 + .25 * toast, cheese_), .13 + 0 * x, strap), mix(.45 + 0 * x, .55 + 0 * x, cheese_) * (1 - strap * .4), (parts, tiles, ao)

def machine(im):
    prof = profile([(-.060, 0, 0), (-.060, .385, .20), (-.150, .392, .235), (-.158, .400, .245), (-.158, .428, .262), (-.150, .432, .268), (-.150, .452, .280), (-.166, .456, .288), (-.170, .505, .320), (-.160, .528, .345), (-.150, .530, .355), (.150, .530, .645), (.160, .528, .655), (.170, .505, .680), (.166, .456, .712), (.150, .452, .720), (.150, .432, .732), (.158, .428, .738), (.158, .400, .755), (.150, .392, .765), (.060, .385, .80), (.060, 0, 1)], .0016)
    x, r = prof(SV[:, 0]); x, r = (np.broadcast_to(a[:, None], TH.shape) for a in (x, r)); P = np.stack([x, r * np.cos(TH), r * np.sin(TH)], -1); ax = np.abs(x); n, fine = noise(P, 8, 3), noise(P, 42, 4, 3); brushed = noise(np.stack([x * 3, r * 60, TH * .6], -1), 3, 5, 3); grime = sm(.1, .7, noise(P, 13, 9, 4))
    brass = mix(rgb(.76, .49, .20), rgb(.95, .69, .34), sm(-.9, .9, n + .3 * brushed)); copper = mix(rgb(.52, .20, .10), rgb(.80, .40, .25), sm(-.7, .7, n)); col = brass * (1 - .10 * grime + .05 * brushed)[..., None]; d = .0004 * brushed; metal = np.ones_like(r); rough = .24 + .07 * brushed + .20 * grime
    well = (r < .388) & (ax < .149); tread = (r > .5285) & (ax < .152); groove = (r > .430) & (r < .4535); col = np.where(well[..., None], rgb(.050, .040, .036) * (1 + .4 * n)[..., None], col); rough = np.where(well, .55, rough); metal = np.where(well, .6, metal); col = np.where((tread | groove)[..., None], copper * np.where(groove, .55, .75)[..., None], col); ao = np.where(tread, .55, np.where(groove, .5, np.where(well, .35 + .4 * sm(.1, .36, r) * 0 + .3, 1.0)))
    mark = np.abs(((TH / (2 * np.pi) * 120) % 1) - .5); notch = (1 - sm(.05, .09, mark)) * sm(.462, .466, r) * (1 - sm(.482, .486, r)) * (ax > .15); d = d - .0025 * notch; col = mix(col, rgb(.10, .055, .025), notch)
    p = Parts(); BR, CO, IR, LE, DK, BL = 0, 1, 2, 3, 4, 5; count = 38; strap_at = (np.pi / 2, 3 * np.pi / 2); near = lambda t, k: min(abs((t - s + np.pi) % (2 * np.pi) - np.pi) for s in strap_at) < k
    for k in range(count): # treads
        t = (k + .5) / count * 2 * np.pi
        if near(t, .172): continue
        p.plate(rect(.158, .0315, .008), .0215, .0055, on_tread(t, 0, .5305), BR, -.004, size=.34); 
        for sx in (-1, 1): p.dome(.0062, .0036, on_tread(t, sx * .128, .5518), CO, 10)
    for t in strap_at: # leather with a medal, stitched
        for f in np.linspace(-.155, .155, 7): p.plate(rect(.176, .0165, .003), .0255, .003, on_tread(t + f, 0, .5305), LE, -.004, size=.36)
        f = on_tread(t, 0, .5562); p.turned([(.074, -.004), (.074, .003), (.071, .0052), (.064, .0052), (.062, .0035), (0, .0035)], f, BR, 44, size=.17)
        for cx, cy, a, b in [(0, .27, .30, .22), (0, .14, .19, .19), (-.40, -.05, .12, .17), (-.15, -.33, .13, .19), (.15, -.33, .13, .19), (.40, -.05, .12, .17)]: o, ex, ey, ez = f; s = .060; p.shell([np.stack([np.cos(q_) * a * s * k_, np.sin(q_) * b * s * k_, 0 * q_ + z_], -1) for q_ in [np.arange(20) / 20 * 2 * np.pi] for k_, z_ in ((1, .0030), (.97, .0060), (.80, .0078), (.45, .0088), (0, .0090))], (o + ex * cx * s + ey * cy * s, ex, ey, ez), BL, .1)
        for sx in (-1, 1):
            for e in (-1, 1): p.bolt(.0082, .0085, on_tread(t + e * .135, sx * .135, .5555), BR, DK)
            for q in np.linspace(-.150, .150, 13): p.plate(rect(.0022, .0062, .001), .0022, .0008, on_tread(t + q, sx * .160, .5555), BL)
    for sx in (-1, 1): # each side: ribs, spokes, hub and a train of gears
        for k in range(48): t = k / 48 * 2 * np.pi; p.plate(rect(.128, .0058, .002), .014, .003, on_side(.252 * np.cos(t), .252 * np.sin(t), sx * .060, t), CO, -.002, size=.3)
        for k in range(24): t = (k + .5) / 24 * 2 * np.pi; p.bolt(.0068, .0075, on_side(.4805 * np.cos(t), .4805 * np.sin(t), sx * .1685), CO, DK)
        for k in range(4):
            t = k * np.pi / 2 + np.pi / 4; out = np.array([(.150, -.030), (.150, .030), (.055, .024), (-.020, .021), (-.150, .034), (-.150, -.034), (-.020, -.021), (.055, -.024)]); f = on_side(.250 * np.cos(t), .250 * np.sin(t), sx * .066, t); p.plate(out, .052, .006, f, IR, -.004, size=.34); p.plate(out * [.86, .50], .058, .003, f, DK, .050, size=.34)
            for q in (.165, .245, .345): p.bolt(.0088, .010, on_side(q * np.cos(t), q * np.sin(t), sx * .1238), BR, DK)
        for k in range(4): t = k * np.pi / 2 + np.pi / 4; p.plate(rect(.020, .040, .006), .072, .006, on_side(.372 * np.cos(t), .372 * np.sin(t), sx * .066, t), BR, -.004)
        p.turned([(.128, 0), (.128, .070), (.120, .080), (.104, .080), (.102, .074), (.090, .074), (.088, .084), (.066, .084), (.064, .100), (.036, .102), (.034, .118), (.030, .124), (0, .124)], on_side(0, 0, sx * .060), BR, 52, True, .30); p.turned([(.1015, .0745), (.0905, .0745)], on_side(0, 0, sx * .060), DK, 52)
        for k in range(8): t = k / 8 * 2 * np.pi; p.bolt(.0062, .007, on_side(.0765 * np.cos(t), .0765 * np.sin(t), sx * .144), CO, DK)
        for y, z, q, teeth, h, c in [(.196, .022, .064, 20, .040, CO), (.276, -.052, .043, 14, .052, BR), (.262, .092, .036, 12, .048, BR), (-.018, .205, .060, 18, .046, BR), (.062, .272, .040, 13, .036, CO), (-.088, .262, .034, 11, .056, CO), (-.202, -.016, .068, 22, .042, BR), (-.286, .060, .039, 13, .052, CO), (-.270, -.088, .034, 11, .036, CO), (.020, -.210, .058, 18, .050, CO), (-.066, -.276, .040, 13, .038, BR), (.098, -.268, .036, 12, .056, BR)]:
            z = z * sx; base = sx * (.060 + h); s = p.rng.random() * 6; p.plate(cog(q, teeth), .016, .0028, on_side(y, z, base, s), c, 0, q * .62, size=.17); p.turned([(q * .64, .003), (q * .64, .012), (q * .56, .012), (q * .56, .003)], on_side(y, z, base), DK, 28, True)
            for a in range(5): t = s + a / 5 * 2 * np.pi; p.plate(rect(q * .30, q * .085, .001), .0125, .002, on_side(y + np.cos(t) * q * .36, z + np.sin(t) * q * .36, base, t), c, .002, size=.17)
            p.turned([(q * .26, 0), (q * .26, .020), (q * .20, .024), (q * .12, .024), (q * .12, .030), (0, .031)], on_side(y, z, base), BR if c == CO else CO, 20, True); p.turned([(.006, 0), (.006, h + .02)], on_side(y, z, sx * .058), DK, 8)
    def metal_tile(c, ro, seed): t, a, b = tile2(6, seed); s = tile2(30, seed + 9)[0]; w = sm(.25, .7, tile2(11, seed + 4)[0]); return mix(rgb(*c) * (1 + .10 * t + .06 * s)[..., None], rgb(*c) * rgb(.62, .52, .44), w * .55), ro + .06 * s + .22 * w, np.ones((T, T))
    t, a, b = tile2(8, 77); cr = np.abs(tile2(14, 78)[0]); hide = mix(rgb(.105, .046, .022), rgb(.24, .115, .055), sm(-.6, .7, t)); hide = mix(hide, rgb(.035, .015, .008), 1 - sm(0, .10, cr)); tiles = [metal_tile((.94, .67, .32), .22, 11), metal_tile((.80, .39, .24), .24, 12), (rgb(.085, .088, .095) * (1 + .3 * tile2(9, 13)[0])[..., None], .46 + .1 * tile2(20, 14)[0], np.full((T, T), .85)), (hide, .58 + .12 * t, np.zeros((T, T))), metal_tile((.16, .13, .11), .42, 15), metal_tile((.99, .82, .48), .16, 16)]
    return P, col, d, rough, metal, (p, tiles, ao)

SKINS = [('emmental', emmental, 0), ('gruyere', gruyere, 1), ('wax', wax, 2), ('donut', donut, 3), ('pizza', pizza, 4), ('machine', machine, 5)]
def normal_of(P, closed):
    du = np.roll(P, -1, 1) - np.roll(P, 1, 1); dv = (np.roll(P, -1, 0) - np.roll(P, 1, 0)) if closed else np.gradient(P, axis=0); n = np.cross(du, dv); l = np.linalg.norm(n, axis=-1, keepdims=True); return n / np.maximum(l, 1e-12), du, dv
def make(name, f, im):
    P, col, d, rough, last, extra = f(im); closed = name in ('donut', 'pizza'); parts, tiles, given = extra or (Parts(), [], 1.0); N, du, dv = normal_of(P, closed); N = blur(N, 3); N /= np.maximum(np.linalg.norm(N, axis=-1, keepdims=True), 1e-9)
    rr = np.hypot(P[..., 1:2], P[..., 2:]); mid = np.stack([np.zeros_like(TH), np.cos(TH), np.sin(TH)], -1) * (rr.max() + rr.min()) / 2 * closed
    if ((P - mid) * N).sum() < 0: N = -N
    coarse = blur(d, 3.5); fine = d - coarse * .85 # the shape takes the big forms and the normal map the rest
    lu, lv = np.maximum(np.linalg.norm(du, axis=-1), 2e-4), np.maximum(np.linalg.norm(dv, axis=-1), 2e-4); gu = (np.roll(fine, -1, 1) - np.roll(fine, 1, 1)) / lu; gv = ((np.roll(fine, -1, 0) - np.roll(fine, 1, 0)) if closed else np.gradient(fine, axis=0)) / lv
    t = np.stack([-gu, -gv, np.ones_like(gu)], -1); t[..., :2] = np.clip(t[..., :2], -1.6, 1.6); t /= np.linalg.norm(t, axis=-1, keepdims=True); ao = np.clip(1 - np.maximum(blur(d, 16) - d, 0) * 34, .25, 1) * np.clip(blur(given, 1.5) if np.ndim(given) else 1, .2, 1)
    strip = lambda pick: np.concatenate([pick(q) for q in tiles] + [np.zeros((T, W - T * len(tiles)) + pick(tiles[0]).shape[2:])], 1) if tiles else None; below = lambda a, b: np.concatenate([a, b], 0) if tiles else np.concatenate([a, np.zeros((T, W) + a.shape[2:])], 0)
    c = below(col, strip(lambda q: q[0])); o = below(np.stack([ao, rough + 0 * TH, last + 0 * TH], -1), strip(lambda q: np.stack([np.ones((T, T)), q[1], q[2]], -1))); t = np.concatenate([t, np.tile([0, 0, 1.], (T, W, 1))], 0); e = T // 20
    if closed: # the picture goes on where the ring meets itself
        for q in (c, o, t): q[H:H + e], q[-e:] = q[:e], q[H - e:H].copy()
    os.makedirs(OUT, exist_ok=True); img = lambda a: Image.fromarray((np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)); path = os.path.join(OUT, name); img(c).save(path + '_albedo.webp', quality=88, method=4); img(o).save(path + '_orm.webp', quality=86, method=4); img(t * .5 + .5).save(path + '_normal.webp', quality=88, method=4)
    nu, nv = (192, 224) if name == 'machine' else (320, 176); S = P + N * coarse[..., None]; U, V = np.meshgrid(np.arange(nu + 1) / nu, np.arange(nv + 1) / nv); cu, cv = U * W - .5, V * H - .5; pad = np.concatenate([S[:, -2:], S, S[:, :2]], 1); pos = np.stack([map_coordinates(pad[..., k], [cv, cu + 2], order=1, mode='grid-wrap' if closed else 'nearest') for k in range(3)], -1)
    if not closed:
        for row, s in ((0, 0), (-1, -1)): pos[row] = [S[s, :, 0].mean(), 0, 0]
    g = pos[:, :-1]; du = np.roll(g, -1, 1) - np.roll(g, 1, 1); dv = np.gradient(g, axis=0)
    if closed: dv[0] = dv[-1] = g[1] - g[-2]
    n = np.cross(du, dv); n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-12); n = np.concatenate([n, n[:, :1]], 1); ref = np.stack([map_coordinates(N[..., k], [np.clip(cv, 0, H - 1), np.clip(cu, 0, W - 1)], order=0) for k in range(3)], -1)
    if (n * ref)[4:-4].sum() < 0: n = -n
    if not closed: n[0], n[-1] = [-1, 0, 0], [1, 0, 0]
    k = (np.arange(nv)[:, None] * (nu + 1) + np.arange(nu)[None]).ravel(); idx = np.concatenate([np.stack([k, k + 1, k + nu + 2], -1), np.stack([k, k + nu + 2, k + nu + 1], -1)]); base = Parts(); base.add(pos.reshape(-1, 3), n.reshape(-1, 3), np.full((n.size // 3, 2), .5), idx, 0); base.uv = [np.stack([U, V * H / (H + T)], -1).reshape(-1, 2)]
    v, m, uv = (np.concatenate(a + b) for a, b in ((base.v, parts.v), (base.n, parts.n), (base.uv, parts.uv))); idx = np.concatenate([base.i[0]] + [i + base.at for i in parts.i])
    out = [np.round(v * 32767).astype('<i2'), np.round(np.clip(m, -1, 1) * 127).astype('i1'), np.round(np.clip(uv, 0, 1) * 65535).astype('<u2'), idx.astype('<u4').reshape(-1)]; at = 0; views = []; acc = []
    for p, ty, ct in zip(out, ('VEC3', 'VEC3', 'VEC2', 'SCALAR'), (5122, 5120, 5123, 5125)): views.append(dict(buffer=0, byteOffset=at, byteLength=p.nbytes)); acc.append(dict(bufferView=len(acc), componentType=ct, count=len(p), type=ty, **({'normalized': True} if ct != 5125 else {}))); at += p.nbytes
    json.dump(dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name=name, mesh=0)], meshes=[dict(name=name, primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2), indices=3)])], accessors=acc, bufferViews=views, buffers=[dict(byteLength=at, uri='data:application/octet-stream;base64,' + base64.b64encode(b''.join(p.tobytes() for p in out)).decode())]), open(path + '.gltf.json', 'w'), separators=(',', ':'))
    print(name, 'reach', np.round(np.abs(v).max(0), 3), len(idx), 'triangles', {e: os.path.getsize(path + e) // 1024 for e in ('_albedo.webp', '_orm.webp', '_normal.webp', '.gltf.json')})

if __name__ == '__main__':
    files = sorted(glob.glob(os.path.join(sys.argv[1], '*.png')))
    for name, f, k in SKINS:
        if len(sys.argv) < 3 or name in sys.argv[2:]: make(name, f, np.asarray(Image.open(files[k]).convert('RGB')) / 255.)
