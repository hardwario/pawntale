# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The Greek legends: a hoplite, a rider with the wings of Pegasus, an oracle, the Minotaur, Medusa and Zeus. Each wears its own chess piece."""
from cast import *
from vikings import pelt, ring_fur, apron, tufts

SIDE = {
    'white': dict(steel=(.80, .56, .30), cloth=(.74, .71, .64), accent=(.012, .085, .23), stone=(.74, .72, .68), wood=(.26, .14, .06), leather=(.20, .095, .042), fur=(.42, .29, .18), horn=(.62, .53, .40), bead=(.016, .010, .007), feather=(.80, .79, .77), hair=(.25, .13, .055)),
    'black': dict(steel=(.120, .066, .036), cloth=(.030, .026, .030), accent=(.170, .006, .016), stone=(.070, .070, .080), leather=(.050, .026, .016), fur=(.050, .032, .024), horn=(.13, .10, .080), bead=(.012, .006, .005), feather=(.035, .034, .042), skin=(.80, .72, .68)),
}
FINISH = dict(steel=(.30, 1), horn=(.38, 0), bead=(.08, 0), feather=(.70, 0), stone=(.55, 0))
IDLE = {}


# ------------------------------------------------ clothes

def flesh(b, names, name='SuperHero', keep=None): return bare(b, lambda n, c: np.isin(n, [f'{x}.{s}' for x in names for s in 'lr'] + list(names)) & (keep(c) if keep is not None else True), 'skin:Male' if name == 'SuperHero' else 'skin:Female', name=name)


def muscles(f, off=.020, low=lambda u: .045 - .030 * bump(np.abs(u), 0, .7), mat='steel', edge='trim', k=1.0):
    """A breastplate in the shape of a strong body, as the Greeks made it."""
    def rise(s, u, t):
        a = np.abs(u); pecs = .017 * np.exp(-((a - .46) / .33) ** 2 - ((t - .375) / .050) ** 2); under_ = -.006 * np.exp(-((a - .44) / .36) ** 2 - ((t - .315) / .012) ** 2); line = -.007 * np.exp(-(a / .045) ** 2) * (t > .06) * (t < .43); abs_ = .0075 * np.exp(-((a - .19) / .13) ** 2) * np.abs(np.sin((t - .085) / .070 * math.pi)) ** .55 * (t > .085) * (t < .295); side_ = .007 * np.exp(-((a - .80) / .16) ** 2 - ((t - .20) / .10) ** 2)
        back = .010 * np.exp(-((a - 2.62) / .26) ** 2 - ((t - .36) / .075) ** 2) - .007 * np.exp(-((a - math.pi) / .06) ** 2) * (t > .06); return off + k * (pecs + under_ + line + abs_ + side_ + back)
    return [plate(f.torso, low, lambda u: .478 - .046 * bump(np.abs(u), 0, .50), rise, trunk, n=54, m=132, mat=mat, edge=edge, tw=.013, bead=.0045, smooth=60)]


def strips(f, y0=1.045, y1=.78, count=22, top=.030, flare=.060, mat='cloth', edge='trim', layers=2, wide=.86):
    """The hanging strips below a breastplate."""
    out = []
    for l in range(layers):
        lo = y1 + (.075 if l else 0); n = count
        for i in range(n):
            a0 = (i + .5 * l) / n * 2 * math.pi; half = math.pi / n * wide; s, h, e = rows(7, y0 - lo, .012, (False, True)); u, hu, eu = rows(3, .05, .008); g = []
            for q, hh in zip(s, h):
                y = y0 - (y0 - lo) * q; t = np.minimum(1.10 - y, .32); r = max(float(np.mean(f.hips.thick(np.array([min(t, .20)]), np.array([a0])))), float(np.mean(f.hips.thick(np.array([t]), np.array([a0]))))) + top + flare * q ** 1.2 + (.010 if l else 0) + .004 * math.sin(i * 2.7); g.append([(r * math.sin(a0 + (x * 2 - 1) * half), y - (.010 * math.cos((x * 2 - 1) * 1.4) if q > .97 else 0), f.hips.a[2] + r * math.cos(a0 + (x * 2 - 1) * half) * .94 + .0) for x in u])
            cell = np.where((e[:-1] & e[1:])[:, None], edge, mat).astype(object) * np.ones((1, len(u) - 1), int); cell[-3:] = edge; out.append(sheet(np.array(g), cell, skirt, False, lambda p: p * V(0, 1, 0), smooth=50))
    return out


def arm_strips(f, end=.17, count=11, mat='cloth', edge='trim', off=.020):
    a = f.arm.a[0] - f.at['upperarm.l'][0]; out = []
    for i in range(count): c = i / count * 360 - 180; out.append(plate(f.arm, .01 - a, end - a + .010 * (i % 2), (lambda i: lambda s, u, t: off + .022 * s + .004 * (i % 2))(i), {'upperarm.l': 1}, c, c + 360 / count * .90, n=5, m=6, mat=mat, edge=edge, tw=.007, bead=.0015, lip=.004))
    return out


def shoulder(f, mat='steel', edge='trim', size=1.0):
    return [plate(f.arm, -.075, .055 * size, lambda s, u, t: .026 * size + .014 * bump(s, .45, .4), {'upperarm.l': .60, 'shoulder.l': .40}, -112, 112, n=9, m=26, mat=mat, edge=edge, tw=.013, bead=.004, smooth=60)]


def greave(f, mat='steel', edge='trim', knee=True):
    """Shin guards with the shape of the muscles and a knee."""
    L = f.shin.long; return [plate(f.shin, lambda u: -.015 + .075 * bump(np.abs(u), math.pi, 1.6), L - .045, lambda s, u, t: .014 + .010 * bump(u, 0, .28) * step(1, .3, s) + .006 * np.exp(-((np.abs(u) - .9) / .4) ** 2 - ((s - .35) / .2) ** 2) + (.012 * np.exp(-(u / .5) ** 2 - ((s - .075) / .06) ** 2) if knee else 0), {'lowerleg.l': 1}, -158, 158, n=20, m=36, mat=mat, edge=edge, tw=.012, bead=.004, smooth=60)]


def sandals(f, mat='leather'):
    """A sole and straps over the bare foot."""
    x = f.at['foot.l'][0] + .006; w = lambda v: {'foot.l': step(.085, .035, v[:, 2]), 'toes.l': step(.035, .085, v[:, 2])}; a = np.arange(28) / 28 * 2 * math.pi; ring = lambda k, y: np.stack([x + .056 * k * np.sin(a) * (1 + .12 * np.cos(a)), np.full(28, y), .018 + .172 * k * np.cos(a)], -1); out = [sheet(np.stack([ring(.01, .001), ring(.97, .001), ring(1, .005), ring(1, .014), ring(.97, .018), ring(.01, .018)]), mat, w, True, V(x, .009, .015), smooth=40)]
    flat = lambda p: np.stack([p[..., 0], np.maximum(p[..., 1], .010), p[..., 2]], -1); out += [plate(f.foot, t - .010, t + .010, lambda s, u, t: .006, w, n=2, m=26, mat=mat, edge=mat, tw=.004, bead=.0015, lip=.006, pull=flat) for t in (.115, .165, .215, .262)]
    out += [plate(f.foot, .03, .245, lambda s, u, t: .0085, w, -9, 9, n=8, m=4, mat=mat, edge=mat, tw=.004, bead=.001, lip=.006, pull=flat)]; L = f.shin.long; return out + [plate(f.shin, L - .050, L - .012, lambda s, u, t: .008, {'lowerleg.l': .7, 'foot.l': .3}, n=3, m=26, mat=mat, edge='trim', tw=.007, bead=.002, lip=.006)]


def sash(f, mat='accent', edge='trim', off=.034, wide=.085, both_=True):
    """A cloth that lies over the left shoulder and runs down to the right hip."""
    fold = lambda s, u, t: off + .006 * np.cos(s * 19 + u * 1.5) + .006 * bump(s, .5, .4); return [plate(f.torso, lambda u: .235 + .170 * np.sin(u) - wide * (1 + .3 * np.cos(u)), lambda u: np.minimum(.235 + .175 * np.sin(u) + wide * (1 + .3 * np.cos(u)), .47), fold, trunk, n=20, m=72, mat=mat, edge=edge, tw=.016, bead=.004, smooth=70)]


def cuff(f, t0=.10, t1=.215, mat='steel', edge='trim'): return [plate(f.lower, t0, t1, lambda s, u, t: .012 + .003 * np.cos(s * 12), {'lowerarm.l': 1}, n=8, m=26, mat=mat, edge=edge, tw=.012, bead=.004)]


def feather(at, d, n_, long, wide, w, mat='feather', tip='feather', bend=.10):
    """One feather: it starts at a place, runs along `d` and lies flat in the plane whose normal is `n_`."""
    d, n_ = unit(d), unit(n_); s = np.cross(n_, d); g = []; t = np.linspace(0, 1, 9)
    for q in t: half = wide * (.30 + .70 * min(q * 4, 1)) * math.sqrt(max(1 - max(q - .72, 0) ** 2 / .0790, 0)) + .0008; m = at + d * long * q - n_ * bend * long * q * q; g.append([m - s * half, m - s * half * .5 + n_ * .003, m + n_ * (.0065 * (1 - q) + .0015), m + s * half * .5 + n_ * .003, m + s * half])
    g = np.array(g); cell = np.full((8, 4), mat, object); cell[6:] = tip; return [sheet(g, cell, w, False, at + d * long * .5 - n_ * 5, smooth=50)]


def wings(at=(.060, 1.375, -.150), size=1.0):
    """The left wing of Pegasus, half open. It is carried on the back plate."""
    out = []; w = {'chest': 1}; o = V(*at); bone = [o, o + V(.13, .125, -.055) * size, o + V(.275, .235, -.085) * size, o + V(.400, .215, -.100) * size]; k = np.linspace(0, 1, 4); at_ = lambda t: V(*[np.interp(t, k, [b[i] for b in bone]) for i in range(3)]); face = V(.16, .02, 1)
    for count, lo, hi, l0, l1, wide, dz, mat, tip in ((11, .22, 1.0, .40, .60, .037, -.020, 'feather', 'accent'), (10, .14, .97, .235, .300, .035, -.004, 'feather', 'feather'), (10, .06, .95, .125, .150, .032, .010, 'feather', 'trim')):
        for i in range(count):
            q = i / (count - 1); t = lo + (hi - lo) * q; a = np.interp(q, [0, .45, 1], [-1.50, -1.18, -.02]); out += feather(at_(t) + unit(face) * (dz + .0022 * i), V(math.cos(a), math.sin(a), -.10), face, (l0 + (l1 - l0) * math.sin(q * 2.2)) * size, wide * size, w, mat, tip)
    g = np.array([at_(t) for t in np.linspace(0, 1, 12)]); out.append(tube(g + unit(face) * .012, np.interp(np.linspace(0, 1, 12), [0, .3, 1], [.032, .030, .013]) * size, 'feather', w, 12, up=face)); out.append(tube(g[:3] + unit(face) * .012, .036 * size, 'trim', w, 14, up=face)); return out


# ------------------------------------------------ heads

def corinth(y=1.50, w={'head': 1}, group='Head', wide=.104, deep=.128, high=.375, mat='steel'):
    """A Corinthian helmet: one piece of bronze with a nose guard and openings for the eyes and the mouth."""
    n, m = 34, 96; u = np.arange(m) / m * 2 * math.pi - math.pi; s = np.linspace(0, 1, n + 1); a = np.abs(u); low = .052 * np.exp(-((a - 1.25) / .42) ** 2) + .016 * np.exp(-((a - math.pi) / .8) ** 2) + .012 * np.exp(-(a / .16) ** 2)
    S, U = np.meshgrid(s, u, indexing='ij'); yy = low[None] * (1 - S) + (high - low[None]) * S + low[None] * S; k = np.clip((yy - .205) / (high - .205), 0, 1); r = 1 / np.sqrt((np.cos(U) / deep) ** 2 + (np.sin(U) / wide) ** 2) * np.maximum(1 - k ** 2.25, .0003) ** .56; A = np.abs(U)
    r = r + .016 * step(.09, .0, yy) * step(1.5, 2.6, A) - .012 * np.exp(-((yy - .110) / .05) ** 2) * step(1.6, 2.6, A) + .012 * np.exp(-(U / .10) ** 2) * step(.10, .17, yy) * step(.30, .20, yy) + .006 * np.exp(-((yy - .222 - .010 * np.cos(U * 2)) / .012) ** 2) * step(2.2, 1.2, A) - .010 * step(.07, .0, yy) * step(.8, .2, A)
    P = np.stack([r * np.sin(U), y + yy, .002 + r * np.cos(U)], -1); ax = lambda q: q * V(0, 1, 0); out = [sheet(P, mat, w, True, ax, group, 60)]; Y_ = P[:, :, 1]
    def patch(us, ys, half, up, mat_, m_=16):
        g = []
        for e in (-1, -.55, .55, 1): p, o = surface(P, Y_, ys + e * half, us); g.append(p + o * (up if abs(e) < 1 else up - .0015))
        return sheet(np.array(g), mat_, w, False, ax, group, 80)
    t = np.linspace(0, 1, 18)
    for k_ in (-1, 1):
        for grow, up, mt in ((1.0, .0025, 'trim'), (.0, .0048, 'void')): out.append(patch(k_ * (.135 - .03 * grow + (.60 + .06 * grow) * t), y + .190 - .004 * t ** 2, (.0165 + .0065 * grow) * np.sin(math.pi * (.05 + .90 * t)) ** .55, up, mt))
    for half, up, mt, hi in ((.058, .0025, 'trim', .142), (.036, .0048, 'void', .136)):
        ys = np.linspace(low[m // 2] + .001, hi, 12); g = []
        for e in (-1, -.5, .5, 1): g.append([(lambda q: q[0] + q[1] * up)(surface(P, Y_, np.array([y + v]), np.array([e * half * (1.35 - .75 * i / 11)])))[0] for i, v in enumerate(ys)])
        out.append(sheet(np.array(g), mt, w, False, ax, group, 80))
    edge = [(lambda q: (q[0] + q[1] * .002)[0])(surface(P, Y_, np.array([y + l + .004]), np.array([b]))) for l, b in zip(low, u)]; out.append(tube(edge + edge[:1], .0050, 'trim', w, 8, group, caps=False)); return out


def laurel(y, rx, rz, w={'head': 1}, group='Head', count=13, size=1.0, rise=.35, mat='trim'):
    """A wreath of golden leaves that meet over the forehead."""
    out = []
    for k in (-1, 1):
        for i in range(count):
            a = k * (math.pi - (i + .3) / count * (math.pi - .12)); at = V(math.sin(a) * rx, y + .012 * math.cos(a), .004 + math.cos(a) * rz); along = V(-k * math.cos(a) * rx, 0, k * math.sin(a) * rz); o = V(math.sin(a), 0, math.cos(a))
            for up in (-1, 1): out += feather(at + o * .004, unit(along) + Y * up * .55 + Y * rise * .3 + o * .32, o + Y * .1, .046 * size, .0100 * size, w, mat, mat, .15)
        out.append(tube([V(math.sin(a) * rx, y + .012 * math.cos(a), .004 + math.cos(a) * rz) for a in k * np.linspace(.1, math.pi, 24)], .0042 * size, mat, w, 7, group))
    for p in out: p.group = group
    return out


def bull(y=1.66):
    """The head of the Minotaur."""
    def shape(p):
        p = p * V(1, 1, 1); p[..., 0] = np.abs(p[..., 0]); q = p - V(0, y, 0)
        d = cone(q, (0, -.21, -.045), (0, -.02, -.020), .125, .100); d = join(d, egg(q, (0, .045, .010), (.100, .092, .110)), .05); d = join(d, cone(q, (0, .020, .060), (0, -.070, .185), .078, .054), .05); d = join(d, egg(q, (0, -.080, .200), (.066, .048, .044)), .025); d = join(d, egg(q, (.052, .052, .078), (.036, .024, .036)), .020); d = join(d, egg(q, (0, -.105, .110), (.052, .038, .085)), .035)
        d = carve(d, egg(q, (.030, -.075, .240), (.014, .011, .020)), .010); d = carve(d, egg(q, (.070, .020, .092), (.020, .014, .022)), .012); d = carve(d, egg(q, (0, -.112, .215), (.052, .0050, .040)), .006)
        e = q - V(.100, .030, -.020); c, s = math.cos(-.35), math.sin(-.35); e = np.stack([c * e[..., 0] - s * e[..., 1], s * e[..., 0] + c * e[..., 1], e[..., 2]], -1); ear = np.maximum(egg(e, (.055, 0, 0), (.075, .034, .022)), -egg(e, (.065, 0, .022), (.050, .020, .018))); return join(d, ear, .015)
    w = lambda v: (lambda k: {'head': k, 'neck': 1 - k})(step(1.47, 1.58, v[:, 1])); p = sculpt(shape, (-.21, y - .30, -.19), (.21, y + .16, .27), .0092, 'fur', w, 'Head', paint=lambda c: np.where((c[:, 2] > .168) & (c[:, 1] < y - .025), 'leather', 'fur').astype(object)); out = [p]; h = {'head': 1}
    for k in (-1, 1):
        t = np.linspace(0, 1, 16); path = np.stack([k * (.070 + .165 * np.sin(t * 1.9)), y + .085 - .030 * np.sin(t * math.pi) + .175 * t ** 2.2, .010 + .075 * t ** 1.5], 1); out.append(tube(path, np.interp(t, [0, .5, .9, 1], [.032, .024, .009, .002]), 'horn', h, 14, 'Head', up=Z)); out += [tube([path[i], path[i + 1]], r, 'trim', h, 14, 'Head', up=Z) for i, r in ((3, .0315), (11, .0165))]
        out += [ball((k * .072, y + .021, .088), .0135, 'bead', h, 12, 'Head'), ball((k * .0755, y + .025, .0985), .0030, 'pearl', h, 6, 'Head')]
    a = np.linspace(-.35 * math.pi, 1.35 * math.pi, 26); out.append(tube(np.stack([.024 * np.cos(a), y - .118 - .024 * np.sin(a) * -1 - .004, .246 + 0 * a], 1), .0052, 'trim', h, 8, 'Head')); out.append(tube([(0, y + .10, .100), (0, y + .06, .122), (0, y + .0, .152)], [.010, .014, .004], 'fur', h, 8, 'Head')); return out


def snake(path, r, w=None, group='Body', mat='trim', head=1.9, eyes='pearl', n=26):
    """A golden snake along a path. It ends in a flat head."""
    path = np.asarray(path, float); k = np.linspace(0, 1, len(path)); t = np.linspace(0, 1, n); p = np.stack([np.interp(t, k, path[:, i]) for i in range(3)], 1)
    for _ in range(3): p[1:-1] = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4
    d = unit(p[-1] - p[-3]); rr = r * np.interp(t, [0, .12, .75, .90, .955, 1], [.55, .95, 1, .80, .80 * head * .62, .80 * head * .55]); out = [tube(p, rr, mat, w, 10, group, up=(.1, .3, 1))]; side = unit(np.cross(d, Y if abs(d[1]) < .9 else Z)); c = p[-1] + d * r * .8; q = ball((0, 0, 0), 1, mat, w, 12, group); q.v = c + np.outer(q.v[:, 0] * r * head * .80, side) + np.outer(q.v[:, 1] * r * head * .52, np.cross(side, d)) + np.outer(q.v[:, 2] * r * head * 1.25, d); out.append(q); return out + [ball(c + d * r * head * .45 + side * k_ * r * head * .52 + np.cross(side, d) * r * head * .30, r * .24, eyes, w, 7, group) for k_ in (-1, 1)]


# ------------------------------------------------ weapons

def star(r0, r1, count, z, mat='trim', lift=.006):
    """A star of long rays on a shield."""
    out = []
    for i in range(count):
        a = i / count * 2 * math.pi; d, s = V(math.sin(a), math.cos(a), 0), V(math.cos(a), -math.sin(a), 0); b = math.pi / count * r0 * .85; out.append(sheet([[d * r0 - s * b + Z * z(r0), d * r0 + Z * (z(r0) + lift), d * r0 + s * b + Z * z(r0)], [d * (r0 + r1) / 2 - s * b * .55 + Z * z((r0 + r1) / 2), d * (r0 + r1) / 2 + Z * (z((r0 + r1) / 2) + lift), d * (r0 + r1) / 2 + s * b * .55 + Z * z((r0 + r1) / 2)], [d * r1 - s * .0008 + Z * z(r1), d * r1 + Z * (z(r1) + .001), d * r1 + s * .0008 + Z * z(r1)]], mat, None, False, V(0, 0, -5), smooth=10))
    return out


def aspis(emblem=None, r=.33, off=.105):
    """The round shield of the Greeks: a deep bowl with a flat rim and a pattern of waves."""
    top = lambda x: off + .010 + .070 * math.sqrt(max(1 - (x / (r * 1.02)) ** 2, 0)); q = np.linspace(1, 0, 12); out = [lathe([(max(k * (r - .040), .001), top(k * (r - .040)) - off) for k in q], (0, 0, off), Z, Y, 56, 'accent', smooth=70), lathe([(r - .046, .016), (r - .040, .030), (r - .010, .024), (r + .004, .014), (r + .004, .004), (r - .040, .002)], (0, 0, off), Z, Y, 56, 'steel', smooth=30), lathe([(.001, .000), (r - .020, .000)], (0, 0, off), Z, Y, 48, 'leather').flip()]
    out += [ball((math.sin(a) * (r - .024), math.cos(a) * (r - .024), off + .027), .0085, 'trim', None, 8) for a in np.arange(24) / 24 * 2 * math.pi] + [lathe([(x - .004, top(x) - off - .001), (x, top(x) - off + .004), (x + .004, top(x) - off - .001)], (0, 0, off), Z, Y, 56, 'trim') for x in (r - .058, r * .52)]
    if emblem is None: out += star(.060, r * .50, 12, lambda x: top(x) + .002) + [lathe([(.062, top(.06) - off - .004), (.056, top(.05) - off + .008), (.030, .098), (.001, .104)], (0, 0, off), Z, Y, 28, 'trim')]
    else: out.append(emblem)
    return out


def dory():
    """The long spear with a leaf blade."""
    out = [tube([(0, y, 0) for y in np.linspace(-.74, 1.0, 8)], [.0125, .0145, .015, .015, .015, .0145, .014, .013], 'wood', None, 10, up=Z), lathe([(.015, -.09), (.019, -.085), (.019, .085), (.015, .09)], mat='leather', n=14), lathe([(.0135, .90), (.021, .915), (.019, .96), (.013, 1.03), (.009, 1.06)], mat='trim', n=16), lathe([(.013, -.66), (.019, -.67), (.018, -.72), (.001, -.80)], mat='steel', n=12)]
    t = np.linspace(0, 1, 15); half = .032 * np.sin(math.pi * t ** .72) ** .85 + .0012; g = np.stack([np.stack([k * half, 1.02 + .28 * t, 0 * t + z], 1) for k, z in ((-1, 0), (0, .0065), (1, 0), (0, -.0065))], 1); p = sheet(g, 'blade', None, True, None, smooth=20); c = p.v[p.f].mean(1); nn = np.cross(p.v[p.f[:, 1]] - p.v[p.f[:, 0]], p.v[p.f[:, 3]] - p.v[p.f[:, 0]]); out.append(p if (nn * (c * V(1, 0, 1))).sum() > 0 else p.flip()); return out


def xiphos(long=.90):
    """A leaf-shaped sword."""
    b = blade(long, .060, .20, .011, .055, .84); y = b.v[:, 1]; b.v[:, 0] *= 1 - .34 * np.exp(-((y - .055 - long * .28) / (long * .17)) ** 2) + .22 * np.exp(-((y - .055 - long * .66) / (long * .16)) ** 2); a = np.linspace(-.095, .036, 18); out = [b, lathe(np.stack([.0150 + .0040 * np.sin((a + .095) / .131 * math.pi), a], 1), n=14, mat='leather', smooth=80), tube([(-.058, .062, 0), (-.030, .050, 0), (.030, .050, 0), (.058, .062, 0)], [.010, .013, .013, .010], 'trim', None, 12, up=Z)]
    return out + [ball((k * .060, .064, 0), .0125, 'trim', None, 12) for k in (-1, 1)] + [lathe([(.001, -.128), (.020, -.124), (.026, -.110), (.018, -.096)], mat='trim', n=18), ball((0, -.126, 0), .010, 'pearl', None, 10)]


def labrys(long=.72):
    """The double axe of the labyrinth."""
    out = [tube([(0, y, 0) for y in np.linspace(-.48, long + .13, 9)], .0165, 'wood', None, 10, up=Z), lathe([(.018, -.13), (.0225, -.12), (.0225, .13), (.018, .14)], mat='leather', n=14), lathe([(.001, -.54), (.018, -.525), (.026, -.50), (.018, -.46)], mat='trim', n=14), lathe([(.018, long - .075), (.032, long - .065), (.034, long), (.032, long + .065), (.018, long + .075)], mat='trim', n=18), lathe([(.018, long + .12), (.026, long + .135), (.018, long + .16), (.001, long + .22)], mat='trim', n=14)]
    out += [tube([(0, y, 0), (0, y + .012, 0)], .0205, 'trim', None, 12, up=Z) for y in (.24, .40)]; t = np.linspace(-1, 1, 25)
    for k in (-1, 1):
        g = np.array([np.stack([k * (x + bow * (1 - t ** 2)), long + t * h, np.full(25, th)], 1) for x, h, bow, th in ((.020, .036, .0, .017), (.070, .040, .004, .013), (.120, .082, .020, .010), (.160, .150, .048, .006), (.176, .186, .062, .0010))])
        for z in (1, -1): out.append(sheet(g * V(1, 1, z), np.repeat(np.array(['steel', 'steel', 'trim', 'blade'], object)[:, None], 24, 1), None, False, V(k * .1, long, -5 * z), smooth=26))
        for e in (0, -1): out.append(sheet(np.stack([g[:, e], g[:, e] * V(1, 1, -1)], 1), 'steel', None, False, V(k * .1, long, 0), smooth=20))
    return out


def asclepius():
    """A staff with a snake around it that guards the stone."""
    out = [tube([(0, y, 0) for y in np.linspace(-1.02, .56, 9)], .0150, 'wood', None, 10, up=Z), lathe([(.016, -.10), (.021, -.095), (.021, .095), (.016, .10)], mat='leather', n=14), lathe([(.001, -1.06), (.017, -1.03), (.014, -.98)], mat='trim', n=12), lathe([(.015, .52), (.030, .54), (.030, .555), (.018, .575), (.034, .598), (.010, .612)], mat='trim', n=18), crystal((0, .690, 0), .042, .070)]
    t = np.linspace(0, 1, 60); a = t * 2 * math.pi * 3.4; r = np.interp(t, [0, .82, .92, 1], [.024, .028, .062, .092]); path = np.stack([r * np.cos(a), .14 + .56 * t ** .95, r * np.sin(a)], 1); return out + snake(path, .0125, n=60, head=2.0)


def scepter(long=.62):
    """The sceptre of the queen: two snakes hold the stone."""
    out = [tube([(0, y, 0) for y in np.linspace(-.42, long, 8)], .0115, 'trim', None, 12, up=Z), lathe([(.012, -.09), (.0185, -.085), (.0185, .085), (.012, .09)], mat='accent', n=14), lathe([(.001, -.47), (.018, -.45), (.020, -.43), (.011, -.41)], mat='trim', n=14), lathe([(.012, long - .05), (.026, long - .035), (.017, long - .010), (.034, long + .018), (.012, long + .034)], mat='trim', n=18), crystal((0, long + .125, 0), .040, .084)]
    for i in range(2): t = np.linspace(0, 1, 50); a = t * 2 * math.pi * 2.25 + i * math.pi; r = np.interp(t, [0, .55, .80, 1], [.018, .022, .072, .058]); out += snake(np.stack([r * np.cos(a), long - .26 + .46 * t, r * np.sin(a)], 1), .0095, n=50, head=2.0)
    return out


def lightning(long=1.10):
    """The bolt of Zeus, held like a sword."""
    y = np.array([.085, .085 + long * .30, .085 + long * .27, .085 + long * .62, .085 + long * .59, .085 + long]); mid = np.array([.0, .040, -.030, .030, -.026, .0]); half = np.array([.022, .034, .034, .028, .028, .0010]); g = np.stack([np.stack([mid + k * half, y + k * .012 * np.array([0, 1, 1, 1, 1, 0]), 0 * y + z], 1) for k, z in ((-1, 0), (0, .013), (1, 0), (0, -.013))], 1); g[-1, [1, 3], 2] *= .1
    p = sheet(g, 'gem', None, True, None, smooth=8); c = g.mean(1)[np.repeat(np.arange(5), 4)]; nn = np.cross(p.v[p.f[:, 1]] - p.v[p.f[:, 0]], p.v[p.f[:, 3]] - p.v[p.f[:, 0]]); out = [p if (nn * (p.v[p.f].mean(1) - c)).sum() > 0 else p.flip()]
    a = np.linspace(-.17, .040, 24); out += [lathe(np.stack([.0155 + .0016 * np.cos(np.arange(24) * math.pi), a], 1), n=16, mat='leather', smooth=80), lathe([(.016, .036), (.030, .046), (.034, .060), (.030, .080), (.020, .092), (.008, .094)], mat='trim', n=20), lathe([(.001, -.215), (.020, -.208), (.028, -.190), (.018, -.168)], mat='trim', n=18)]
    for k in (-1, 1): out += feather(V(k * .020, .058, .0), V(k * 1, .42, 0), Z, .125, .024, None, 'trim', 'trim', .02) + feather(V(k * .020, .056, -.001), V(k * 1, .10, 0), Z, .095, .020, None, 'trim', 'trim', .02)
    return out


# ------------------------------------------------ the figures

LIMBS = ('upperarm', 'lowerarm', 'hand', 'upperleg', 'lowerleg', 'foot', 'toes', 'shoulder', 'neck', 'chest')


def warrior(b, f, **k):
    """Bare arms and legs, a breastplate, strips, shin guards and sandals."""
    return flesh(b, LIMBS, keep=lambda c: ((c[:, 1] > 1.40) | (np.abs(c[:, 0]) > .20) | (c[:, 1] < .95)) & (c[:, 1] < 1.56)) + muscles(f, **k) + both(greave(f) + sandals(f) + cuff(f))


def pawn():
    b = body(); f = fit(b); out = warrior(b, f, mat='cloth', edge='trim', k=.35) + face(b, low=1.45) + strips(f, mat='cloth', edge='accent') + both(arm_strips(f, edge='accent') + shoulder(f, 'cloth')) + belt(f, y=1.050, h=.046, mat='accent', off=.034)
    # Scales of bronze over the linen.
    out += [plate(f.torso, .125, .255, lambda s, u, t: .027 + .0035 * np.abs(np.sin(u * 14)) * np.abs(np.sin(s * math.pi * 4)) ** .5, trunk, n=26, m=132, mat='steel', edge='trim', tw=.010, bead=.003, smooth=30)]
    out += corinth() + [lathe([(.026, .368), (.034, .374), (.034, .382), (.018, .390), (.018, .400)], (0, 1.50, .002), mat='trim', w={'head': 1}, group='Head', n=20), ball((0, 1.940, .002), .046, 'steel', {'head': 1}, 22, 'Head')] + cape(width=.40, bottom=.62, flare=.62, mat='accent', folds=5)
    return b, out + held(f, 'r', dory()) + held(f, 'l', aspis(r=.275))


def knight():
    b = body(); f = fit(b); out = warrior(b, f) + face(b, low=1.45) + strips(f, mat='accent', edge='trim') + both(arm_strips(f, mat='accent') + shoulder(f) + wings()) + belt(f, y=1.050, h=.046, mat='trim', off=.034) + corinth(high=.345)
    h = horsehead(.315, (0, 1.768, -.012), mat='steel', hair='accent', low=.16); h.group = 'Head'; h.w = {'head': 1}; out.append(h)
    return b, out + held(f, 'r', xiphos()) + held(f, 'l', aspis(relief((.013, -.215, .175), .42, thick=.24), r=.265))


def bishop():
    b = body(r=1, l=.35); f = fit(b); out = face(b, low=1.40) + flesh(b, ('upperarm', 'lowerarm', 'hand', 'shoulder')) + hair('Hair_Beard', 'whitehair', size=1.06) + braided(f)
    gown = robe(f, low=.03, wide=.35, folds=15, depth=.020, edge='accent'); out += [plate(f.torso, .06, .49, lambda s, u, t: .018 + .004 * np.cos(u * 15) * step(1, .3, s), trunk, n=16, m=96, mat='cloth', edge='trim', tw=.012, smooth=70)] + gown + sash(f) + apron(gown[0].surface, 1.05, .30, .115, point=.02) + belt(f, y=1.060, h=.040, mat='trim', off=.030)
    out += both([plate(f.arm, -.085, .09, lambda s, u, t: .014 + .030 * s + .005 * np.cos(u * 6) * s, {'upperarm.l': .7, 'shoulder.l': .3}, n=9, m=44, mat='cloth', edge='accent', tw=.016, bead=.003, ends=(False, True), smooth=70)] + cuff(f, .14, .20, 'trim')) + cape(width=.44, bottom=.07, flare=.86, mat='accent', sweep=.24, clasp=True)
    hat = mitre(1.735)[:3]; hat[0].mat = np.array(['cloth'] * len(hat[0].f)); w = {'head': 1}; out += hat + laurel(1.752, .116, .127, size=1.12) + [lathe([(.106, -.020), (.117, -.015), (.119, .0), (.110, .006)], (0, 1.735, 0), mat='accent', w=w, group='Head', n=40, squash=.93), ball((0, 2.103, 0), .024, 'trim', w, 16, 'Head')]
    return b, out + held(f, 'r', asclepius())


def braided(f):
    """A long white beard in curls."""
    w = {'head': .75, 'chest': .25}; out = []
    for x, lo, z in ((-.034, 1.44, .118), (-.012, 1.405, .132), (.012, 1.40, .134), (.034, 1.435, .118), (0, 1.43, .118)): t = np.linspace(0, 1, 14); out.append(tube([(x * (1 + .4 * q) + .005 * math.sin(q * 11 + x * 90), 1.60 - (1.60 - lo) * q, .078 + (z - .078) * math.sin(q * 1.9) + .004 * math.cos(q * 11)) for q in t], np.interp(t, [0, .3, .8, 1], [.018, .021, .013, .003]), 'whitehair', w, 9, 'Head'))
    return out


def rook():
    b = body(); f = fit(b); out = flesh(b, LIMBS[:-2] + ('chest', 'neck'), keep=lambda c: ((c[:, 1] > 1.30) | (np.abs(c[:, 0]) > .20) | (c[:, 1] < .95)) & (c[:, 1] < 1.50)) + muscles(f, off=.024, k=1.15) + strips(f, mat='leather', edge='trim', flare=.080, y1=.72) + both(greave(f) + sandals(f) + cuff(f, .06, .215) + shoulder(f, size=1.25)) + belt(f, y=1.050, h=.075, mat='leather', off=.038)
    out += pelt(f, wide=.330, front=.205, y0=1.53, y1=1.335, thick=.036) + bull() + tower(y=1.782, r=.098, high=.225, w={'head': 1}, eyes=False, flare=1.30, merlons=7) + cape(width=.46, bottom=.40, flare=.84, mat='accent', clasp=False)
    return b, out + held(f, 'r', labrys())


def queen():
    b = body('base/Superhero_Female_FullBody.gltf', l=.35); f = fit(b, True); out = face(b, 'skin:Female', 1.44) + bare(b, lambda n, c: np.isin(n, [f'{x}.{s}' for x in ('upperarm', 'lowerarm', 'hand', 'shoulder') for s in 'lr'] + ['neck', 'chest']) & ((c[:, 1] < 1.46) | (n != 'neck')) & ((c[:, 1] > 1.385) | (np.abs(c[:, 0]) > .17) | ((c[:, 1] > 1.350) & (np.abs(c[:, 0]) < .075))), 'skin:Female', name='Superhero') + hair('Hair_Long', 'hair:2')
    gown = robe(f, low=.03, wide=.37, folds=17, mat='cloth', edge='trim', waist=1.045, off=.022, depth=.018, tail=.35); out += [plate(f.torso, .04, lambda u: .425 - .025 * bump(np.abs(u), 0, .5), lambda s, u, t: .014 + .0030 * np.cos(u * 17), trunk, n=16, m=110, mat='cloth', edge='trim', tw=.018, bead=.004, smooth=70)] + gown + sash(f, off=.024, wide=.060) + belt(f, y=1.050, h=.050, mat='trim', off=.034) + apron(gown[0].surface, 1.035, .30, .105, 'accent', point=.03)
    out += both([plate(f.arm, -.05, .06, lambda s, u, t: .012 + .018 * s, {'upperarm.l': .7, 'shoulder.l': .3}, -120, 120, n=7, m=30, mat='steel', edge='trim', tw=.012, bead=.004, smooth=60)]) + cape(width=.40, bottom=.05, flare=1.0, mat='accent', sweep=.30, clasp=True)
    # Snakes around her arms.
    for k in (-1, 1):
        t = np.linspace(0, 1, 60); a = t * 2 * math.pi * 2.6; at = f.lower.a + f.lower.d * (.055 + .125 * t)[:, None]; r = np.array([float(np.mean(f.lower.thick(np.array([.055 + .125 * q]), np.array([x])))) for q, x in zip(t, a)]) + .008; path = at + (np.cos(a) * r)[:, None] * f.lower.f + (np.sin(a) * r)[:, None] * f.lower.s; path = path * V(k, 1, 1); out += snake(path, .0085, {f'lowerarm.{"l" if k > 0 else "r"}': 1}, n=60)
    out += [plate(f.neck, -.035, .012, lambda s, u, t: .008 + .040 * (1 - s) ** 1.5, {'neck': .4, 'chest': .6}, n=6, m=40, mat='trim', edge='trim', tw=.007)]
    # The points of her crown are snakes.
    w = {'head': 1}; c = V(0, 1.735, .004); r = .094; out += [lathe([(r - .006, -.020), (r + .006, -.018), (r + .010, .0), (r + .006, .016), (r - .006, .018)], c, mat='trim', w=w, group='Crown', n=48, squash=.92)] + [ball(c + V(math.sin(a) * (r + .010) * .92, 0, math.cos(a) * (r + .010)), .0075, 'pearl', w, 8, 'Crown') for a in (np.arange(9) + .5) / 9 * 2 * math.pi]
    for i in range(9):
        a = i / 9 * 2 * math.pi; d, s = V(math.sin(a) * .92, 0, math.cos(a)), V(math.cos(a), 0, -math.sin(a)); h = .118 + .020 * (i % 2) + (.018 if i == 0 else 0); t = np.linspace(0, 1, 16); sway = (1 if i % 2 else -1); out += snake([c + d * (r + .004 + .016 * q + .020 * math.sin(q * 5.2) * q + .022 * step(.84, 1, q)) + s * sway * .015 * math.sin(q * 5.6) + Y * (.010 + h * min(q / .92, 1) + .010 * step(.80, .92, q) - .008 * step(.92, 1, q)) for q in t], .0118, w, 'Crown', head=1.75)
    return b, out + held(f, 'r', scepter())


def king():
    b = body(); f = fit(b); out = warrior(b, f) + face(b, low=1.45) + hair('Hair_Beard', 'whitehair', size=1.07) + hair('Hair_SimpleParted', 'whitehair', size=1.02) + braided(f)
    coat = robe(f, low=.50, wide=.30, folds=15, depth=.014, edge='accent', n=14, off=.020); out += coat + strips(f, mat='accent', edge='trim', y1=.80, layers=1, top=.044, flare=.070) + both(shoulder(f, size=1.15) + arm_strips(f, mat='cloth')) + belt(f, y=1.050, h=.055, mat='trim', off=.040) + sash(f, off=.046, wide=.060)
    out += cape(width=.52, bottom=.04, flare=1.14, sweep=.36, mat='accent', edge='trim', folds=9, top=1.50)
    c = circlet(1.758, .100, .070, 8, lean=.20, pearl=.009, band=.026) + laurel(1.752, .104, .114, group='Crown', size=1.15); w = {'head': 1}
    for a in (0, math.pi / 2): out.append(tube([(math.sin(a) * .100 * k * .92, 1.780 + .108 * math.sqrt(max(1 - k * k, 0)), .004 + math.cos(a) * .100 * k) for k in np.linspace(-1, 1, 17)], .0080, 'trim', w, 8, 'Crown', up=X if a == 0 else Z))
    top = V(0, 1.892, .004); out += [ball(top, .018, 'trim', w, 14, 'Crown'), tube([top + Y * k for k in (.01, .085)], .010, 'trim', w, 8, 'Crown', up=Z), tube([top + Y * .054 + X * k for k in (-.034, .034)], .010, 'trim', w, 8, 'Crown', up=Z), lathe([(.094, .02), (.098, .05), (.082, .098), (.045, .118), (.001, .124)], (0, 1.752, .004), mat='accent', w=w, group='Crown', n=28, squash=.92)]
    return b, out + c + held(f, 'r', lightning())
