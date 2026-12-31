# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The vikings: mail, leather and fur. Nobody has horns on the helmet, because real ones had none. Each wears its own chess piece."""
from cast import *

SIDE = {
    'white': dict(cloth=(.46, .40, .30), leather=(.115, .055, .026), hair=(.52, .30, .11), stone=(.42, .43, .42), wood=(.27, .15, .07), fur=(.66, .60, .50), dark=(.24, .25, .28)),
    'black': dict(cloth=(.040, .034, .032), leather=(.045, .026, .018), hair=(.17, .035, .012), wood=(.060, .034, .020), fur=(.075, .058, .048)),
}
IDLE = {}


# ------------------------------------------------ clothes

def tunic(f, low=.66, wide=.30, mat='mail', edge='trim', waist=1.07, off=.016, folds=9, depth=.010, tw=.018):
    """A shirt of mail or cloth that reaches over the thighs."""
    return [plate(f.torso, .045, lambda u: .475 - .035 * bump(np.abs(u), 0, .45), lambda s, u, t: off, trunk, n=16, m=56, mat=mat, edge=mat, tw=.01)] + robe(f, low=low, wide=wide, folds=folds, mat=mat, edge=edge, waist=waist, off=off, depth=depth, n=12, m=72)


def short_sleeves(f, end=.17, mat='mail', edge='trim', wide=.016):
    a = f.arm.a[0] - f.at['upperarm.l'][0]; w = lambda v: (lambda x: {'shoulder.l': 1 - step(-.02, .06, x), 'upperarm.l': step(-.02, .06, x)})(v[:, 0] - f.at['upperarm.l'][0])
    return [plate(f.arm, -.06 - a, end - a, lambda s, u, t: .014 + wide * step(.3, 1, s), w, n=10, m=36, mat=mat, edge=edge, tw=.014, bead=.003, ends=(False, True))]


def shirt(f, mat='cloth'):
    """Long sleeves with wrapped lower arms."""
    L = f.at['hand.l'][0] - f.at['upperarm.l'][0]; a = f.arm.a[0] - f.at['upperarm.l'][0]; e = f.lower.long
    w = lambda v: (lambda x: {'shoulder.l': 1 - step(.0, .06, x), 'upperarm.l': step(0, .06, x) * (1 - step(L / 2 - .05, L / 2 + .05, x)), 'lowerarm.l': step(L / 2 - .05, L / 2 + .05, x)})(v[:, 0] - f.at['upperarm.l'][0])
    return [plate(f.arm, -.02 - a, L - a - .01, lambda s, u, t: .009 + .008 * bump(s, .42, .12) + .002 * np.cos(u * 5 + s * 11), w, n=16, m=32, mat=mat, edge=mat, tw=.01)] + bracer(f)


def apron(P, y0=1.03, y1=.42, wide=.10, mat='accent', edge='trim', off=.016, point=.05):
    """A cloth that hangs down in front of a skirt and lies on it. `P` are the points of the skirt."""
    n, m = 16, 8; s, _, e = rows(n, y0 - y1, .018, (False, True)); u, _, eu = rows(m, wide * 2, .014); g = []
    for q in s:
        row = []
        for x_ in u * 2 - 1:
            y = y0 - (y0 - y1) * q - point * (1 - abs(x_)) * q ** 3; x = x_ * wide * (1 + .22 * q); i = np.interp(-y, -P[:, 0, 1], np.arange(len(P))); a, b = int(i), min(int(i) + 1, len(P) - 1); r = P[a] * (1 - i + a) + P[b] * (i - a); r = r[r[:, 2] > 0]; o = np.argsort(r[:, 0]); row.append((x, y, float(np.interp(x, r[o, 0], r[o, 2]))))
        g.append(row)
    g = np.array(g); z = g[..., 2]
    for _ in range(3): z = np.maximum(z, (np.roll(z, 1, 1) + np.roll(z, -1, 1)) / 2 * (np.arange(z.shape[1]) % (z.shape[1] - 1) > 0)); z[1:-1] = np.maximum(z[1:-1], (z[:-2] + z[2:]) / 2)
    g[..., 2] = z + off; cell = np.where((e[:-1] & e[1:])[:, None] | (eu[:-1] & eu[1:])[None], edge, mat).astype(object); return [sheet(g, cell, skirt, False, V(0, .7, -5), smooth=70)]


def bracer(f, mat='leather', edge='trim'):
    e = f.lower.long; out = [plate(f.lower, .055, e - .012, lambda s, u, t: .015 + .004 * (1 - s), {'lowerarm.l': 1}, n=8, m=26, mat=mat, edge=edge, tw=.010, bead=.003)]
    out += [plate(f.lower, t - .006, t + .006, lambda s, u, t: .021, {'lowerarm.l': 1}, n=2, m=24, mat='dark', edge='dark', tw=.004, bead=.002) for t in (.10, .145)]; return out


def trousers(f, mat='cloth', wrap='leather', boot='leather'):
    """Trousers, bands wound around the shins, and boots of leather with fur."""
    L = f.shin.long; knee = lambda v: (lambda k: {'upperleg.l': 1 - k, 'lowerleg.l': k})(step(f.at['lowerleg.l'][1] + .07, f.at['lowerleg.l'][1] - .07, v[:, 1]))
    out = [plate(f.thigh, .0, f.thigh.long + .09, lambda s, u, t: .012 + .016 * bump(s, .78, .16) + .003 * np.cos(u * 7), knee, n=16, m=36, mat=mat, edge=mat, tw=.01, smooth=70)]
    out.append(plate(f.shin, .03, L - .06, lambda s, u, t: .014 + .0045 * np.abs(np.sin((s * 7 + u / (2 * math.pi)) * math.pi)) ** .6, {'lowerleg.l': 1}, n=52, m=30, mat=wrap, edge=wrap, tw=.006, smooth=50))
    out += [plate(f.shin, .012, .058, lambda s, u, t: .034, {'lowerleg.l': 1}, n=3, m=26, mat='accent', edge='accent', tw=.006, bead=.003), ring_fur(f.shin, L - .075, .026, {'lowerleg.l': 1})]; return out + boots(f, boot)


def boots(f, mat='leather', sole='dark'):
    flat = lambda p: np.stack([p[..., 0], np.maximum(p[..., 1], .012), p[..., 2]], -1); w = lambda v: {'foot.l': step(.085, .035, v[:, 2]), 'toes.l': step(.035, .085, v[:, 2])}; L = f.shin.long
    out = [plate(f.foot, .0, .318, lambda s, u, t: .014 + .003 * step(.6, .9, s) - .016 * np.maximum(s - .85, 0), w, n=20, m=30, mat=mat, edge=mat, tw=.008, bead=.001, lip=.14, pull=flat, smooth=70), plate(f.shin, L - .10, L + .015, lambda s, u, t: .018, {'lowerleg.l': .5, 'foot.l': .5}, n=6, m=26, mat=mat, edge=mat, tw=.008)]
    x = f.at['foot.l'][0] + .006; a = np.arange(28) / 28 * 2 * math.pi; ring = lambda k, y: np.stack([x + .060 * k * np.sin(a), np.full(28, y), .015 + .172 * k * np.cos(a)], -1)
    out.append(sheet(np.stack([ring(.01, .001), ring(.97, .001), ring(1, .005), ring(1, .014), ring(.97, .018), ring(.01, .018)]), sole, w, True, V(x, .009, .015), smooth=40))
    return out


def tufts(P, mids, mat='fur', w=None, group='Body'):
    s = sheet(P, mat, w, True, None, group, 80); f = s.f; near = mids[np.repeat(np.arange(P.shape[0] - 1), P.shape[1])]; nn = np.cross(s.v[f[:, 1]] - s.v[f[:, 0]], s.v[f[:, 3]] - s.v[f[:, 0]])
    return s if (nn * (s.v[f].mean(1) - near)).sum() > 0 else s.flip()


def ring_fur(limb, t, r, w, mat='fur', flat=1.3, m=44, out=.012, group='Body'):
    """A roll of fur around an arm, a leg or the neck."""
    u = np.arange(m) / m * 2 * math.pi - math.pi; b = np.arange(10) / 10 * 2 * math.pi; tt = t if callable(t) else (lambda u: np.full(np.shape(u), float(t))); mid = limb.point(tt(u), u, limb.thick(tt(u), u) + out); away = np.cos(u)[:, None] * limb.f + np.sin(u)[:, None] * limb.s
    rr = r * (1 + .16 * np.sin(u[:, None] * 17 + 2.3 * b[None]) + .12 * np.sin(u[:, None] * 29 + b[None] * 3)); P = mid[:, None] + (rr * np.cos(b))[..., None] * away[:, None] + (rr * np.sin(b) * flat)[..., None] * limb.d; g = np.concatenate([P, P[:1]]); return tufts(g, np.concatenate([mid, mid[:1]]), mat, w, group)


def pelt(f, wide=.31, front=.18, y0=1.50, y1=1.24, thick=.030, mat='fur', open_=.0):
    """A thick fur over the shoulders."""
    out = mantle(f, mat=mat, edge=mat, y0=y0, y1=y1, wide=wide, front=front, folds=.010, off=.016, tw=.02, n=16)
    p = out[0]; a = np.arctan2(p.v[:, 0], p.v[:, 2]); d = unit(p.v * V(1, 0, 1) + V(0, .10, .02)); lum = np.sin(a * 23 + p.v[:, 1] * 70) * .5 + np.sin(a * 41 - p.v[:, 1] * 120) * .5; p.v = p.v + d * (thick * .35 * (1 + lum))[:, None]
    n, m = 60, 10; u = np.arange(n) / n * 2 * math.pi - math.pi; b = np.arange(m) / m * 2 * math.pi; k = 1.0; rx, rz = wide * .985, front * .985; r = 1 / np.sqrt((np.sin(u) / rx) ** 2 + (np.cos(u) / rz) ** 2); mid = np.stack([r * np.sin(u), y0 - (y0 - y1) * (1 - .10 * np.abs(np.sin(u))), -.02 + r * np.cos(u)], 1); away = np.stack([np.sin(u), 0 * u, np.cos(u)], 1)
    rr = thick * (1 + .20 * np.sin(u[:, None] * 19 + 2 * b[None]) + .15 * np.sin(u[:, None] * 31 - b[None])); g = mid[:, None] + (rr * np.cos(b))[..., None] * away[:, None] + (rr * np.sin(b) * 1.5)[..., None] * Y; g = np.concatenate([g, g[:1]]); out.append(tufts(g, np.concatenate([mid, mid[:1]]), mat, p.w)); return out


def brooch(at, r=.026, w={'chest': 1}): return [lathe([(.001, .010), (r * .35, .011), (r * .5, .006), (r * .85, .009), (r, .004), (r, -.004)], at, V(at[0] * .8, .35, 1), Y, 24, 'trim', w), ball(V(*at) + V(0, .003, .010), r * .30, 'pearl', w, 10)]


def braid(path, r=.020, mat='hair', w={'head': 1}, group='Head', ring_=True, turns_=7):
    """A plait of three strands."""
    path = np.asarray(path, float); k = np.linspace(0, 1, len(path)); t = np.linspace(0, 1, 40); p = np.stack([np.interp(t, k, path[:, i]) for i in range(3)], 1)
    for _ in range(4): p[1:-1] = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4
    d = unit(np.gradient(p, axis=0)); side = unit(np.cross(d, V(0, 0, 1) if abs(d[20, 2]) < .8 else X)); top = np.cross(side, d); size = r * np.interp(t, [0, .1, .8, 1], [.8, 1, .85, .45]); out = []
    for i in range(3):
        a = t * turns_ * 2 * math.pi + i * 2 * math.pi / 3; q = p + side * (np.sin(a) * size * .62)[:, None] + top * (np.sin(2 * a) * size * .30)[:, None]; out.append(tube(q, size * .56, mat, w, 7, group, up=(0, .1, 1)))
    if ring_: out.append(tube([p[35], p[37]], r * .85, 'trim', w, 10, group))
    return out


def long_beard(kind='hair:1', long=.20, braids=1):
    """A full beard that ends in plaits with a golden ring."""
    w = {'head': .75, 'chest': .25}; out = hair('Hair_Beard', kind, size=1.06); m = 'hair' if kind != 'whitehair' else 'whitehair'; xs = (0,) if braids == 1 else (-.030, .030)
    for x in xs: out += braid([(x * .8, 1.585, .092), (x, 1.54, .128), (x * 1.1, 1.54 - long * .6, .150), (x * 1.1, 1.54 - long, .148)], .024 if braids == 1 else .017, m, w)
    return out


# ------------------------------------------------ helmets

def spangen(y=1.735, wide=.110, deep=.128, high=.150, goggles=True, tail=True, mat='steel', w={'head': 1}, group='Head'):
    """A helmet of four plates with a guard around the eyes, as found in Norway."""
    n, m = 12, 64; s = np.linspace(0, 1, n + 1); u = np.arange(m) / m * 2 * math.pi - math.pi; S, U = np.meshgrid(s, u, indexing='ij'); c = V(0, y, .004); r = 1 / np.sqrt((np.cos(U) / deep) ** 2 + (np.sin(U) / wide) ** 2) * np.maximum(1 - S ** 2.1, .0004) ** .58; P = np.stack([r * np.sin(U), y + high * S, .004 + r * np.cos(U)], -1)
    out = [sheet(P, mat, w, True, lambda q: q * V(0, 1, 0), group, 45)]; yy = P[:, :, 1]
    out.append(plate_ring(P, yy, y + .012, .013, .006, 'trim', w))
    for a in (0, math.pi / 2):
        t = np.linspace(-1, 1, 27); path = [];
        for q in t: sgn = 0 if q >= 0 else math.pi; h = 1 - abs(q) ** 1.6 * .97; rr = float(1 / math.sqrt((math.cos(a) / deep) ** 2 + (math.sin(a) / wide) ** 2)) * max(1 - h ** 2.1, .0004) ** .58 + .002; path.append(c + V(rr * math.sin(a + sgn), high * h, rr * math.cos(a + sgn)))
        out.append(tube(path, .0125, 'trim', w, 8, group, flat=.40, up=X if a == 0 else Z, caps=False))
    for k in range(4):
        a = (k + .5) * math.pi / 2; out += [ball(c + V(math.sin(a) * wide * q, h, math.cos(a) * deep * q), .0055, 'trim', w, 8, group) for q, h in ((1.03, .013),)]
    if goggles:
        z0 = lambda x: .004 + deep * math.sqrt(max(1 - (x / (wide * 1.03)) ** 2, 0)) + .008
        for k in (-1, 1):
            a = np.linspace(0, 2 * math.pi, 26); ringp = np.array([(k * .040 + .037 * math.cos(b), y - .028 + .030 * math.sin(b), z0(k * .040 + .037 * math.cos(b))) for b in a]); out.append(tube(ringp, .0072, 'trim', w, 8, group, flat=.75, caps=False))
            t = np.linspace(.0, 1, 7); out.append(tube([(k * (.076 + .020 * q), y - .025 + .018 * q, z0(k * .076) - .060 * q) for q in t], .0085, mat, w, 8, group))
        out.append(sheet([[(d * (.010 + .004 * q), y + .010 - .085 * q, z0(0) + .004 + .012 * math.sin(q * 2.2) + (.006 if d == 0 else 0)) for d in (-1, 0, 1)] for q in np.linspace(0, 1, 6)], 'trim', w, False, V(0, y, 0), group, 30))
    if tail:
        a0 = 72 * RAD; a = np.linspace(a0, 2 * math.pi - a0, 40); g = [[(1 / math.sqrt((math.cos(b) / (deep + .004 + .020 * q)) ** 2 + (math.sin(b) / (wide + .004 + .022 * q)) ** 2)) * V(math.sin(b), 0, math.cos(b)) + V(0, y + .004 - .20 * q, .004) for b in a] for q in np.linspace(0, 1, 8)]; out.append(sheet(g, 'mail', {'head': .75, 'chest': .25}, False, lambda q: q * V(0, 1, 0), group, 70))
    return out


def logs(y=1.50, r=.124, high=.335, w={'head': 1}, group='Head', count=16):
    """A tower of oak logs with iron bands, pointed like a palisade, and battlements of planks."""
    c = V(0, y, .005); out = []; body_ = high * .70
    for i in range(count):
        a = (i + .5) / count * 2 * math.pi; d = V(math.sin(a), 0, math.cos(a)); rr = r * math.sin(math.pi / count) * 1.10; jig = .006 * math.sin(i * 2.4)
        out.append(tube([c + d * r * 1.02 + Y * 0, c + d * r * .97 + Y * body_ * .5, c + d * r * .97 + Y * (body_ + .012 + jig)], [rr, rr * .98, rr * .96], 'wood', w, 9, group, up=d))
    out.append(lathe([(r * .92, .0), (r * .90, body_ + .01), (.001, body_ + .01)], c, mat='dark', w=w, group=group, n=32))
    for yy, h in ((.018, .013), (body_ * .42, .010), (body_ - .008, .010)): out.append(lathe([(r * 1.08, yy - h), (r * 1.165, yy - h + .003), (r * 1.165, yy + h - .003), (r * 1.08, yy + h)], c, mat='dark', w=w, group=group, n=48)); out += [ball(c + V(math.sin(a) * r * 1.17, yy, math.cos(a) * r * 1.17), .0065, 'trim', w, 8, group) for a in np.arange(12) / 12 * 2 * math.pi]
    # A platform and battlements.
    out.append(lathe([(r * .90, body_ + .004), (r * 1.26, body_ + .012), (r * 1.26, body_ + .030), (.001, body_ + .030)], c, mat='wood', w=w, group=group, n=40, smooth=28)); out.append(lathe([(r * 1.25, body_ + .014), (r * 1.285, body_ + .016), (r * 1.285, body_ + .026), (r * 1.25, body_ + .028)], c, mat='trim', w=w, group=group, n=40)); n = 7
    for i in range(n):
        a0, a1 = (i + .20 - .5) / n * 2 * math.pi, (i + .80 - .5) / n * 2 * math.pi
        for j in range(3):
            a = a0 + (a1 - a0) * (j + .5) / 3; d = V(math.sin(a), 0, math.cos(a)); h = high - .008 * (j != 1); out.append(tube([c + d * r * 1.13 + Y * (body_ + .024), c + d * r * 1.14 + Y * (h - .014), c + d * r * 1.14 + Y * h], [.0165, .0162, .006], 'wood', w, 8, group, up=d))
        a = np.linspace(a0, a1, 6); out.append(tube([c + V(math.sin(q), 0, math.cos(q)) * r * 1.275 + Y * (body_ + .055) for q in a], .0055, 'dark', w, 6, group))
    # An iron plate with slits for the eyes.
    f_ = lambda a, yy, o: c + V(math.sin(a), 0, math.cos(a)) * (r * 1.165 + o) + Y * yy; mid = body_ * .77
    P = np.array([[f_(a, mid + e * .030, o) for a in np.linspace(-.95, .95, 25)] for e, o in ((-1, -.012), (-1, .002), (-.8, .005), (.8, .005), (1, .002), (1, -.012))]); out.append(sheet(P, np.array(['trim', 'trim', 'steel', 'trim', 'trim'], object)[:, None].repeat(24, 1), w, False, lambda q: q * V(0, 1, 0), group, 40))
    for k in (-1, 1): out += [sheet([[f_(k * (.12 + .56 * q), mid + e * h * (1 - .5 * q ** 3), o) for q in np.linspace(0, 1, 9)] for e in (-1, 1)], m_, w, False, lambda q: q * V(0, 1, 0), group) for h, o, m_ in ((.0165, .0062, 'trim'), (.0110, .0075, 'void'))]
    return out


def seer(y=1.735):
    """The high hood of a seer: felt and fur, in the shape of the bishop with its cut."""
    w = {'head': 1}; out = mitre(y)[:1]; out[0].mat = np.array(['leather'] * len(out[0].f))
    a = np.arange(52) / 52 * 2 * math.pi; b = np.arange(10) / 10 * 2 * math.pi; mid = np.stack([.108 * np.sin(a), y + .004 + 0 * a, .114 * np.cos(a)], 1); away = np.stack([np.sin(a), 0 * a, np.cos(a)], 1); rr = .024 * (1 + .18 * np.sin(a[:, None] * 17 + 2 * b) + .12 * np.sin(a[:, None] * 29 - b)); g = mid[:, None] + (rr * np.cos(b))[..., None] * away[:, None] + (rr * np.sin(b) * 1.2)[..., None] * Y; out.append(tufts(np.concatenate([g, g[:1]]), np.concatenate([mid, mid[:1]]), 'fur', w, 'Head'))
    out.append(ball((0, y + .366, 0), .022, 'trim', w, 16, 'Head'))
    # Runes of gold.
    def rune(at, k, lines): return [tube([V(*at) + V(x0 * k, y0 * k, 0), V(*at) + V(x1 * k, y1 * k, -.10 * k * (y1 - y0) * 0)], .0038, 'trim', w, 6, 'Head') for x0, y0, x1, y1 in lines]
    out += rune((-.012, y + .10, .131), .030, ((0, -1, 0, 1), (0, 1, .7, .4), (0, .3, .7, -.3)))
    return out


# ------------------------------------------------ weapons

def round_shield(emblem=None, r=.33, off=.115):
    """Planks, a rim of raw hide and an iron boss."""
    c = (0, 0, off); s = np.linspace(1, 0, 8); prof = [(max(k * (r - .014), .001), .004 + .020 * (1 - k * k)) for k in s]; d = lathe(prof, c, Z, Y, 48, 'accent'); q = d.v[d.f].mean(1); an = np.arctan2(q[:, 0], q[:, 1]); d.mat = np.where((np.floor(an / (math.pi / 4) + 8) % 2) > 0, 'accent', 'cloth').astype(object); out = [d]
    out += [lathe([(r - .018, -.010), (r + .004, -.010), (r + .008, .002), (r + .002, .013), (r - .018, .012)], c, Z, Y, 48, 'leather'), lathe([(.001, -.004), (r - .010, -.004)], c, Z, Y, 48, 'wood').flip(), ] + ([] if emblem is not None else [lathe([(.092, .020), (.090, .030), (.066, .032), (.060, .058), (.036, .078), (.001, .084)], c, Z, Y, 28, 'steel')])
    out += [ball((math.sin(x) * .079, math.cos(x) * .079, off + .031), .0065, 'trim', None, 8) for x in np.arange(8) / 8 * 2 * math.pi] + [ball((math.sin(x) * (r - .008), math.cos(x) * (r - .008), off + .014), .0065, 'dark', None, 8) for x in np.arange(16) / 16 * 2 * math.pi]
    return out + ([emblem] if emblem is not None else [])


def viking_sword(long=.90, wide=.058, grip=.10):
    out = [blade(long, wide, .12, .010, .050, .80)]
    for y, w_, h in ((.044, .066, .014), (-grip - .004, .050, .012)): out.append(tube([(x, y + .010 * (1 if y > 0 else -1) * (abs(x) / w_) ** 2, 0) for x in np.linspace(-w_, w_, 9)], [h * .7, h, h, h, h, h, h, h, h * .7], 'trim', None, 10, up=Z, flat=1.0))
    out += [ball((x, -grip - .022, 0), rr, 'trim', None, 14, stretch=(1, 1, .75)) for x, rr in ((0, .024), (-.026, .017), (.026, .017))]; a = np.linspace(-grip, .036, 20); out.append(lathe(np.stack([.0150 + .0016 * np.cos(np.arange(20) * math.pi), a], 1), n=14, mat='leather', smooth=80)); return out


def dane_axe(long=.72):
    """A long axe with one broad blade."""
    out = [tube([(0, y, 0) for y in np.linspace(-.48, long + .07, 9)], .0165, 'wood', None, 10, up=Z), lathe([(.018, -.13), (.0225, -.12), (.0225, .13), (.018, .14)], mat='leather', n=14), lathe([(.001, -.53), (.018, -.52), (.022, -.49), (.017, -.46)], mat='trim', n=14), lathe([(.018, long - .075), (.027, long - .070), (.027, long + .060), (.018, long + .066)], mat='dark', n=14)]
    t = np.linspace(-1, 1, 23); rows_ = []
    for x, lo, hi, thick in ((.020, .050, .045, .018), (.070, .062, .050, .014), (.140, .125, .085, .010), (.205, .205, .125, .006), (.236, .235, .140, .0010)): rows_.append(np.stack([x + .034 * (1 - t ** 2) * (x / .236) ** 2, long + np.where(t < 0, t * lo, t * hi), np.full(23, thick)], 1))
    g = np.array(rows_)
    for z in (1, -1): out.append(sheet(g * V(1, 1, z), np.repeat(np.array(['dark', 'dark', 'blade', 'blade'], object)[:, None], 22, 1), None, False, V(.1, long, -5 * z), smooth=26))
    for e in (0, -1): out.append(sheet(np.stack([g[:, e], g[:, e] * V(1, 1, -1)], 1), 'dark', None, False, V(.1, long, 0), smooth=20))
    out.append(lathe([(.020, 0), (.022, .012), (.014, .050), (.017, .058), (.001, .070)], (-.014, long - .005, 0), -X, Y, 10, 'dark')); out += [tube(np.stack([.095 + .022 * np.cos(a), long - .012 + .022 * np.sin(a), 0 * a + z * .0135], 1), .0030, 'trim', None, 6, up=Z, caps=False) for z in (1, -1) for a in (np.linspace(0, 2 * math.pi, 18),)]; return out


def rune_staff():
    """A crooked branch that holds the stone."""
    t = np.linspace(-1.02, .52, 16); out = [tube([(.007 * math.sin(y * 7), y, .006 * math.cos(y * 5)) for y in t], .0155 + .002 * np.sin(t * 23), 'wood', None, 9, up=Z), lathe([(.016, -.10), (.021, -.095), (.021, .095), (.016, .10)], mat='leather', n=14), lathe([(.001, -1.06), (.017, -1.03), (.014, -.98)], mat='dark', n=12)]
    for i in range(4):
        a = i / 4 * 2 * math.pi + .4; d = V(math.cos(a), 0, math.sin(a)); q = np.linspace(0, 1, 11); out.append(tube([V(0, .50, 0) + d * (.008 + .070 * math.sin(k * 2.75)) + Y * (.27 * k) + V(.004 * math.sin(k * 9 + i), 0, 0) for k in q], np.linspace(.012, .004, 11), 'wood', None, 7, up=Z))
    out += [lathe([(.018, .47), (.024, .475), (.024, .515), (.018, .52)], mat='trim', n=14), crystal((0, .650, 0), .038, .066)]
    for k in (-1, 1): out += [tube([(k * .030, .50, .012), (k * .046, .42, .016), (k * .040, .36, .014)], .0028, 'leather', None, 5), ball((k * .040, .350, .014), .011, 'pearl', None, 8)] 
    return out


def volva(long=.62):
    """The iron staff of a wise woman, like a basket of twisted bars."""
    out = [tube([(0, y, 0) for y in np.linspace(-.42, long, 8)], .0115, 'dark', None, 12, up=Z), lathe([(.012, -.09), (.0185, -.085), (.0185, .085), (.012, .09)], mat='leather', n=14), lathe([(.001, -.47), (.018, -.45), (.020, -.43), (.011, -.41)], mat='trim', n=14)]
    out += [lathe([(.011, y - .014), (.022, y - .008), (.022, y + .008), (.011, y + .014)], mat='trim', n=16) for y in (long - .10, long - .02, .20)]
    for i in range(6):
        t = np.linspace(0, 1, 15); a = i / 6 * 2 * math.pi + t * 1.5; r = .010 + .056 * np.sin(t * math.pi) ** .8; out.append(tube(np.stack([r * np.cos(a), long - .01 + .26 * t, r * np.sin(a)], 1), .0055, 'trim', None, 7))
    out += [crystal((0, long + .125, 0), .036, .080), lathe([(.010, long + .245), (.018, long + .255), (.010, long + .27), (.001, long + .30)], mat='trim', n=12)]; return out


# ------------------------------------------------ the figures

def legs(f, **k): return both(trousers(f, **k))


def pawn():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b, 'skin:Male') + tunic(f, low=.70, mat='cloth', edge='accent', wide=.29, folds=8, tw=.022) + both(shirt(f, 'cloth')) + legs(f, mat='leather', wrap='cloth')
    # A coat of leather with rivets over the shirt.
    out += [plate(f.torso, .07, lambda u: .452 - .040 * bump(np.abs(u), 0, .45), lambda s, u, t: .026, trunk, n=14, m=52, mat='leather', edge='accent', tw=.018, bead=.004)] + belt(f, y=1.055, h=.050) + [plate(f.neck, -.03, .045, lambda s, u, t: .014 + .034 * (1 - s), {'neck': .4, 'chest': .6}, n=6, m=36, mat='accent', edge='accent', tw=.012, bead=.004)]
    out += spangen(1.735, high=.125) + [lathe([(.018, .118), (.030, .126), (.030, .134), (.018, .142), (.018, .150)], (0, 1.735, .004), mat='trim', w={'head': 1}, group='Head', n=20), ball((0, 1.923, .004), .044, 'steel', {'head': 1}, 22, 'Head')] + hair('Hair_Beard', 'hair:1', size=1.04)
    out += held(f, 'r', spear()) + held(f, 'l', round_shield(r=.30)); return b, out


def knight():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b) + tunic(f, low=.66, folds=10) + both(short_sleeves(f) + shirt(f)) + legs(f) + belt(f, y=1.055, h=.050) + long_beard(braids=2, long=.14)
    out += spangen(1.735, high=.140) + pelt(f, wide=.30, front=.185, y1=1.30); h = horsehead(.285, (0, 1.822, -.012), mat='steel', hair='trim', low=.16); h.group = 'Head'; h.w = {'head': 1}; out.append(h)
    out += cape(width=.44, bottom=.24, flare=.86, mat='accent', clasp=False) + held(f, 'r', viking_sword()) + held(f, 'l', round_shield(relief((.015, -.255, .135), .50, thick=.24))); return b, out


def bishop():
    b = body(r=1, l=.35); f = fit(b); out = face(b, low=1.40) + bare(b, lambda n, c: np.char.startswith(n, 'hand') | (np.char.startswith(n, 'lowerarm') & (np.abs(c[:, 0]) > .62)), 'skin:Male', name='SuperHero') + long_beard('whitehair', long=.26)
    gown = robe(f, low=.03, wide=.36, folds=10, depth=.018, edge='accent'); out += [plate(f.torso, .06, .50, lambda s, u, t: .020 + .010 * bump(u, 0, .8), trunk, n=14, m=52, mat='cloth', edge='cloth', tw=.01)] + gown + both(sleeves(f, flare=.075, edge='accent', start=-.135, puff=.012)) + pelt(f, wide=.335, front=.215, y1=1.25, thick=.034) + [plate(f.neck, -.045, .050, lambda s, u, t: .010 + .050 * (1 - s) ** 1.6, {'neck': .5, 'chest': .5}, n=9, m=36, mat='cloth', edge='accent', tw=.012, ends=(False, True))]
    out += seer() + belt(f, y=1.07, h=.05, mat='leather', off=.030) + apron(gown[0].surface, 1.045, .40, .085)
    # Bones, no: amber and silver on a cord.
    for i, x in enumerate(np.linspace(-1, 1, 11)): out.append(ball((x * .115, 1.215 - .055 * (1 - x * x), float(f.torso.a[2] + f.torso.thick(.23, x * .6) * math.cos(x * .6)) + .092 - .030 * x * x), .012 if i % 2 else .015, 'pearl' if i % 2 else 'trim', {'chest': 1}, 10))
    return b, out + held(f, 'r', rune_staff())


def rook():
    b = body(); f = fit(b); out = gloves(b) + tunic(f, low=.62, wide=.33, off=.024, folds=11) + both(short_sleeves(f, end=.20, wide=.024) + shirt(f, 'leather') + pauldron(f, 1.10, bands=2, mat='leather')) + legs(f, mat='leather', wrap='cloth') + belt(f, y=1.055, h=.075, off=.036)
    out += [plate(f.torso, .10, lambda u: .40 - .02 * bump(np.abs(u), 0, .5), lambda s, u, t: .036 + .012 * bump(u, 0, .9), trunk, n=12, m=52, mat='accent', edge='trim', tw=.016, bead=.004)] + pelt(f, wide=.36, front=.225, y0=1.53, y1=1.29, thick=.042) + logs() + cape(width=.46, bottom=.40, flare=.84, mat='fur', edge='fur', folds=5, clasp=False)
    return b, out + held(f, 'r', dane_axe())


def queen():
    b = body('base/Superhero_Female_FullBody.gltf', l=.35); f = fit(b, True); out = face(b, 'skin:Female', 1.44) + bare(b, lambda n, c: np.char.startswith(n, 'hand'), 'skin:Female', name='Superhero') + bare(b, lambda n, c: np.isin(n, ['neck', 'chest', 'shoulder.l', 'shoulder.r']) & (c[:, 1] > 1.36) & (c[:, 1] < 1.46), 'skin:Female', name='Superhero') + hair('Hair_Long', 'hair:2')
    out += [plate(f.torso, .04, lambda u: .435 - .03 * bump(np.abs(u), 0, .5), lambda s, u, t: .014, trunk, n=14, m=56, mat='accent', edge='trim', tw=.018, bead=.004)] + (gown := robe(f, low=.03, wide=.36, folds=10, mat='accent', edge='trim', waist=1.045, off=.024, depth=.018, tail=.35)) + both(sleeves(f, mat='accent', edge='trim', flare=.045, end=-.02))
    # An apron held by two brooches, as women wore it.
    out += [plate(f.torso, .055, .395, lambda s, u, t: .026, trunk, -62, 62, n=12, m=26, mat='cloth', edge='trim', tw=.018, bead=.003)] + apron(gown[0].surface, 1.04, .22, .140, 'cloth') + belt(f, y=1.045, h=.040, mat='leather', off=.040)
    for k in (-1, 1): out += brooch((k * .088, 1.372, .148), .030)
    for i, x in enumerate(np.linspace(-1, 1, 9)): out.append(ball((x * .082, 1.350 - .045 * (1 - x * x), .150 + .012 * (1 - x * x)), .0095, 'pearl' if i % 2 else 'trim', {'chest': 1}, 10))
    out += pelt(f, wide=.265, front=.150, y0=1.485, y1=1.37, thick=.030) + cape(width=.40, bottom=.06, flare=.96, mat='cloth', sweep=.26, clasp=False)
    w = lambda v: {'head': step(1.44, 1.56, v[:, 1]), 'chest': 1 - step(1.44, 1.56, v[:, 1])}
    for k in (-1, 1): out += braid([(k * .080, 1.70, .045), (k * .100, 1.60, .070), (k * .110, 1.48, .135), (k * .098, 1.34, .175), (k * .092, 1.16, .170)], .023, 'hair', w)
    return b, out + circlet(1.722, .092, .125, 9) + held(f, 'r', volva())


def king():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b) + (coat := tunic(f, low=.60, wide=.33, folds=10, off=.020)) + both(short_sleeves(f) + shirt(f, 'accent') + pauldron(f, 1.0, bands=2, mat='steel')) + legs(f, mat='accent', wrap='leather') + belt(f, y=1.055, h=.060, mat='leather', off=.034) + apron(coat[-1].surface, 1.03, .56, .095, point=.03)
    out += [plate(f.torso, .12, lambda u: .42 - .03 * bump(np.abs(u), 0, .5), lambda s, u, t: .030 + .010 * bump(u, 0, .3), trunk, n=12, m=52, mat='steel', edge='trim', tw=.016, bead=.004)] + pelt(f, wide=.35, front=.225, y0=1.52, y1=1.27, thick=.044) + long_beard(braids=2, long=.20) + hair('Hair_SimpleParted', 'hair:1')
    out += cape(width=.52, bottom=.05, flare=1.14, sweep=.36, mat='accent', edge='fur', clasp=False)
    c = circlet(1.750, .100, .075, 8, lean=.22, pearl=.009, band=.036); w = {'head': 1}
    for a in (0, math.pi / 2): out.append(tube([(math.sin(a) * .100 * k * .92, 1.775 + .105 * math.sqrt(max(1 - k * k, 0)), .004 + math.cos(a) * .100 * k) for k in np.linspace(-1, 1, 17)], .0085, 'trim', w, 8, 'Crown', up=X if a == 0 else Z))
    top = V(0, 1.884, .004); out += [ball(top, .018, 'trim', w, 14, 'Crown'), tube([top + Y * k for k in (.01, .085)], .010, 'trim', w, 8, 'Crown', up=Z), tube([top + Y * .054 + X * k for k in (-.034, .034)], .010, 'trim', w, 8, 'Crown', up=Z), lathe([(.094, .02), (.099, .05), (.084, .092), (.045, .112), (.001, .118)], (0, 1.752, .004), mat='steel', w=w, group='Crown', n=28, squash=.92)]
    return b, out + c + held(f, 'r', viking_sword(1.10, .072, .15))
