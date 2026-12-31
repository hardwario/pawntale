# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The robots: shells of painted metal on dark joints, with light in their eyes. Each has the shape of its own chess piece."""
from cast import *

SIDE = {
    'white': dict(panel=(.72, .74, .77), joint=(.055, .060, .070), trim=(.80, .50, .16), accent=(.012, .060, .26), cloth=(.10, .11, .13)),
    'black': dict(panel=(.022, .023, .027), joint=(.016, .017, .020), trim=(.62, .34, .10), accent=(.26, .010, .014), cloth=(.020, .020, .024)),
}
FINISH = dict(panel=(.26, .0), joint=(.42, .85), accent=(.30, 0))
IDLE = {'pawn': [(0, 'one/Idle_Loop', 0), (2.5, 'one/Idle_Loop', 2.5)], 'knight': [(0, 'one/Idle_Loop', 0), (2.5, 'one/Idle_Loop', 2.5)]}


def shell(rings, w, at=(0, 0, 0), up=Y, front=Z, n=36, e=2.7, group='Body', smooth=33, side=1.0):
    """A hard shell around an axis. A ring is: height, half width, half depth, material up to the next ring, and how far
    its middle is moved ahead."""
    up = unit(np.asarray(up, float)); front = np.asarray(front, float); front = unit(front - up * (front @ up)); s = np.cross(up, front); u = np.arange(n) / n * 2 * math.pi; k = (np.abs(np.sin(u)) ** e + np.abs(np.cos(u)) ** e) ** (-1 / e)
    P = np.array([np.asarray(at, float) + up * r[0] + (np.sin(u) * k * r[1] * side)[:, None] * s + (np.cos(u) * k * r[2] + (r[4] if len(r) > 4 else 0))[:, None] * front for r in rings]); mats = np.array([r[3] or 'panel' for r in rings[:-1]], object)[:, None].repeat(n, 1)
    p = sheet(P, mats, w, True, None, group, smooth); mid = P.mean(1)[np.repeat(np.arange(len(rings) - 1), n)]; f = p.f; nn = np.cross(p.v[f[:, 1]] - p.v[f[:, 0]], p.v[f[:, 3]] - p.v[f[:, 0]]); return p if (nn * (p.v[f].mean(1) - mid)).sum() > 0 else p.flip()


def seam(y, a, b, mat='panel', z=0.0, deep=.0045, wide=.004):
    """A groove between two panels."""
    return [(y - wide, a, b, 'joint', z), (y - wide * .8, a - deep, b - deep, 'joint', z), (y + wide * .8, a - deep, b - deep, 'joint', z), (y + wide, a, b, mat, z)]


def drum(at, axis, r, half, w, mat='joint', cap='trim'):
    """A joint: a short cylinder with a cap at both ends."""
    return [lathe([(.001, -half), (r * .55, -half), (r * .60, -half + .004), (r * .92, -half + .004), (r, -half + .010), (r, half - .010), (r * .92, half - .004), (r * .60, half - .004), (r * .55, half), (.001, half)], at, axis, V(.3, .8, .5), 26, mat, w, mats=[cap, cap, mat, mat, mat, mat, mat, cap, cap], smooth=30)]


def lamp(at, r, w, front=Z, group='Body', deep=.010):
    """A round light with a ring."""
    return [lathe([(r * 1.35, -deep), (r * 1.35, .003), (r * 1.10, .006), (r * 1.02, .001)], at, front, Y, 28, 'trim', w, group=group), lathe([(r * 1.04, -.002), (r * .8, .003), (.001, .006)], at, front, Y, 28, 'gem', w, group=group)]


def pipe(path, r, w, mat='joint', rings=0): return [tube(path, r, mat, w, 8)] + [tube([path[i], np.asarray(path[i]) + (np.asarray(path[i + 1]) - np.asarray(path[i])) * .25], r * 1.35, 'trim', w, 8) for i in range(1, 1 + rings)]


# ------------------------------------------------ the body

def torso(f, big=1.0, deep=1.0, core=True, pack=True):
    out = []; w = {'chest': 1}; k, d = big, deep
    out.append(shell([(1.205, .080 * k, .075 * d, 'accent'), (1.215, .100 * k, .092 * d, 'accent'), (1.245, .118 * k, .108 * d, 'accent'), *seam(1.262, .126 * k, .114 * d, 'panel', .002), (1.33, .172 * k, .142 * d, 'panel', .008), (1.40, .190 * k, .148 * d, 'panel', .006), *seam(1.418, .189 * k, .144 * d, 'panel', .004), (1.455, .165 * k, .118 * d, 'panel', -.006), (1.485, .115 * k, .088 * d, 'trim', -.012), (1.492, .096 * k, .076 * d, 'joint', -.014), (1.480, .070, .060, 'joint', -.014)], w, n=48, e=3.0))
    # Slanted plates over the chest with a light between them.
    for k_ in (-1, 1):
        q, r_ = np.linspace(0, 1, 13), np.linspace(0, 1, 5); g = np.array([[(lambda u, y: V((.183 * k + .010) * math.sin(u), y, .006 + (.142 * d + .012) * (abs(math.cos(u)) ** .72)))(k_ * (.17 + .98 * a), 1.408 - .020 * a - (.072 - .030 * a) * b) for a in q] for b in r_]); lift = .010 * np.minimum(1, 5 * np.minimum.outer(np.minimum(r_, 1 - r_) + .02, np.ones(13))) * np.minimum(1, 7 * (np.minimum(q, 1 - q) + .02))[None]; g += unit(g * V(1, 0, 1))  * lift[..., None]
        cell = np.full((4, 12), 'accent', object); cell[0] = cell[-1] = 'trim'; cell[:, 0] = cell[:, -1] = 'trim'; out.append(sheet(g, cell, w, False, V(0, 1.37, -.4), smooth=30))
    if core: out += lamp(V(0, 1.355, .150 * d + .004), .021, w, V(0, .1, 1), deep=.03)
    out += [shell([(0, .030, .010, 'joint'), (.004, .030, .010, 'joint'), (.004, .001, .001, 'joint')], w, V(s * .085, 1.29 - i * .016, .131 * d - i * .006), V(s * .15, -.25, 1), Y, 12, 4) for s in (-1, 1) for i in range(2)]
    # The spine: rings that slide into each other.
    y0, y1, c = 1.045, 1.225, 7
    for i in range(c):
        y = y0 + (y1 - y0) * i / c; h = (y1 - y0) / c; q = .074 + .010 * abs(i / (c - 1) - .5) * 2; ww = {n: x for n, x in zip(('hips', 'spine', 'spine.2'), (max(1 - i / 2, 0), max(1 - abs(i - 2.5) / 2.5, 0), max((i - 2) / 4, 0)))}; t = sum(ww.values()); out.append(shell([(y, q * .86, q * .80, 'joint'), (y + h * .25, q, q * .92, 'joint'), (y + h * .75, q, q * .92, 'joint'), (y + h, q * .86, q * .80, 'joint')], {n: x / t for n, x in ww.items() if x > 0}, n=28, e=2.2))
    for s in (-1, 1): out += pipe([(s * .070, 1.05, .055), (s * .098, 1.10, .070), (s * .100, 1.17, .078), (s * .085, 1.235, .080)], .0085, lambda v: trunk(v), 'trim')
    if not pack: return out
    # A box on the back with vents.
    out.append(shell([(1.24, .060 * k, .020, 'joint', -.105 * d), (1.25, .090 * k, .040, 'panel', -.112 * d), (1.41, .100 * k, .046, 'panel', -.118 * d), (1.43, .080 * k, .030, 'joint', -.108 * d)], w, n=30, e=4)); out += [shell([(0, .058 * k, .005, 'joint'), (.003, .056 * k, .004, 'joint'), (.003, .001, .001, 'joint')], w, V(0, 1.285 + i * .024, -.118 * d - .0445), V(0, 0, -1), Y, 16, 4) for i in range(5)]
    return out


def pelvis(f, big=1.0, legs=True):
    w = {'hips': 1}; k = big; out = [shell([(.875, .040 * k, .045, 'accent', .0), (.890, .062 * k, .066, 'accent', .0), (.935, .098 * k, .088, 'panel', -.004), *seam(.960, .118 * k, .094, 'panel', -.006), (1.010, .132 * k, .100, 'panel', -.008), (1.040, .118 * k, .090, 'trim', -.008), (1.050, .098 * k, .078, 'joint', -.008), (1.040, .060, .060, 'joint', -.008)], w, n=40, e=2.9)]
    out += lamp(V(0, .985, .099), .013, w) ; at = f.at['upperleg.l']
    if legs: out += both(drum(V(at[0] + .020, at[1] + .005, at[2] + .008), X, .062 * k, .050, {'hips': .5, 'upperleg.l': .5}))
    return out


def leg(f, big=1.0, thin=1.0, foot_=True):
    """Thigh, knee, shin and foot of one side."""
    a, b, c = f.at['upperleg.l'], f.at['lowerleg.l'], f.at['foot.l']; k = big * thin; out = []; L = np.linalg.norm(b - a); w1, w2 = {'upperleg.l': 1}, {'lowerleg.l': 1}; kk = {'upperleg.l': .5, 'lowerleg.l': .5}
    out.append(shell([(.055, .045 * k, .048 * k, 'joint'), (.070, .062 * k, .066 * k, 'panel'), (.130, .077 * k, .082 * k, 'panel', .004), *seam(.185, .078 * k, .084 * k, 'accent', .006), *seam(.215, .077 * k, .083 * k, 'panel', .006), (L - .110, .068 * k, .074 * k, 'panel', .006), (L - .070, .058 * k, .064 * k, 'trim', .004), (L - .064, .048 * k, .054 * k, 'joint', .002), (L - .070, .030, .030, 'joint')], w1, a, b - a, Z, 32, 2.6))
    out += [tube([a + (b - a) * .80, a + (b - a) * 1.0], .034 * k, 'joint', w1, 12)] + drum(b + V(0, 0, .004), X, .050 * k, .056 * k, kk)
    out.append(shell([(0, .050 * k, .040 * k, 'panel'), (.012, .050 * k, .040 * k, 'panel'), (.024, .034 * k, .026 * k, 'accent'), (.026, .001, .001, 'accent')], kk, b + V(0, .004, .046 * k), V(0, .10, 1), Y, 26, 2.6))
    M = np.linalg.norm(c - b); d = unit(c - b); out.append(shell([(.040, .040 * k, .044 * k, 'joint'), (.052, .058 * k, .060 * k, 'panel', -.004), (.110, .071 * k, .078 * k, 'panel', -.010), *seam(.150, .072 * k, .080 * k, 'panel', -.012), (.215, .068 * k, .074 * k, 'panel', -.010), (M - .095, .052 * k, .056 * k, 'panel', -.002), *seam(M - .080, .051 * k, .055 * k, 'accent', .0), (M - .050, .052 * k, .056 * k, 'trim', .002), (M - .043, .042 * k, .046 * k, 'joint'), (M - .050, .026, .026, 'joint')], w2, b, d, Z, 32, 2.6))
    out.append(shell([(0, .020, .105, 'accent'), (.007, .020, .105, 'accent'), (.012, .012, .094, 'accent'), (.012, .001, .001, 'accent')], w2, b + d * .185 + V(0, 0, .064 * k), V(0, .03, 1), Y, 18, 3)); out.append(tube([c + V(0, .075, 0), c + V(0, -.02, .0)], .027, 'joint', {'lowerleg.l': .5, 'foot.l': .5}, 12))
    if foot_:
        x = c[0] + .004; wf = {'foot.l': 1}; wt = {'toes.l': 1}; q = k ** .6
        out.append(shell([(.003, .052 * q, .090 * q, 'joint', -.008), (.016, .056 * q, .096 * q, 'panel', -.008), (.045, .054 * q, .092 * q, 'panel', -.010), (.082, .044 * q, .060 * q, 'panel', -.026), (.100, .036 * q, .044 * q, 'trim', -.034), (.104, .026, .032, 'joint', -.034), (.09, .010, .010, 'joint', -.034)], wf, V(x, 0, .0), Y, Z, 30, 3.2))
        out.append(shell([(.003, .050 * q, .052 * q, 'joint', .138), (.014, .054 * q, .056 * q, 'accent', .138), (.034, .050 * q, .050 * q, 'accent', .132), (.050, .036 * q, .034 * q, 'accent', .120), (.052, .001, .001, 'accent', .116)], wt, V(x + .003, 0, 0), Y, Z, 28, 2.8)); out += drum(V(x, .068, c[2] + .0), X, .030, .052 * q, wf)
    return out


def arm(f, big=1.0, thin=1.0, pads=1.0):
    """Shoulder, upper arm, elbow, lower arm and the back of the hand."""
    a, b, c = f.at['upperarm.l'], f.at['lowerarm.l'], f.at['hand.l']; k = big * thin; L, M = b[0] - a[0], c[0] - b[0]; w1, w2 = {'upperarm.l': 1}, {'lowerarm.l': 1}; ks = {'shoulder.l': .5, 'upperarm.l': .5}; ke = {'upperarm.l': .5, 'lowerarm.l': .5}
    out = [ball(a + V(.005, 0, 0), .058 * k, 'joint', ks, 20), tube([a - V(.075, .010, 0), a], .042 * k, 'joint', {'shoulder.l': 1}, 12)]
    out.append(shell([(.045, .036 * k, .036 * k, 'joint'), (.055, .050 * k, .050 * k, 'panel'), (.100, .056 * k, .056 * k, 'panel'), *seam(.135, .056 * k, .056 * k, 'accent'), *seam(.155, .055 * k, .055 * k, 'panel'), (L - .062, .048 * k, .048 * k, 'trim'), (L - .056, .038 * k, .038 * k, 'joint'), (L - .062, .022, .022, 'joint')], w1, a, b - a, Z, 28, 2.5))
    out += [tube([a + (b - a) * .78, b], .026 * k, 'joint', w1, 12)] + drum(b, Y, .040 * k, .044 * k, ke)
    out.append(shell([(.028, .032 * k, .032 * k, 'joint'), (.040, .048 * k, .050 * k, 'panel'), (.085, .058 * k, .062 * k, 'panel'), *seam(.115, .058 * k, .062 * k, 'panel'), (M - .080, .050 * k, .052 * k, 'panel'), *seam(M - .060, .048 * k, .050 * k, 'accent'), (M - .035, .050 * k, .052 * k, 'trim'), (M - .028, .040 * k, .042 * k, 'joint'), (M - .010, .032 * k, .034 * k, 'joint'), (M + .012, .032 * k, .034 * k, 'joint')], w2, b, c - b, Z, 28, 2.6))
    out.append(shell([(0, .014, .070, 'accent'), (.006, .014, .070, 'accent'), (.010, .008, .060, 'accent'), (.010, .001, .001, 'accent')], w2, b + (c - b) * .45 + Y * .058 * k, Y, X, 16, 3))
    if pads:
        # A pad over the shoulder.
        s = pads * big; out.append(shell([(-.085, .098 * s, .098 * s, 'trim'), (-.079, .102 * s, .102 * s, 'panel'), (-.030, .102 * s, .100 * s, 'panel'), *seam(-.012, .099 * s, .097 * s, 'accent'), *seam(.010, .095 * s, .093 * s, 'panel'), (.042, .080 * s, .078 * s, 'panel'), (.060, .055 * s, .052 * s, 'panel'), (.066, .001, .001, 'panel')], {'upperarm.l': .62, 'shoulder.l': .38}, a + V(.045, .015, 0), V(.42, 1, 0), Z, 32, 2.8))
    h = f.at['hand.l']; out.append(shell([(0, .036, .040, 'panel'), (.008, .036, .040, 'panel'), (.013, .028, .032, 'accent'), (.014, .001, .001, 'accent')], {'hand.l': 1}, h + V(.052, .018, .0), Y, X, 20, 3)); return out


def neck_(f, r=.046, y1=1.60):
    y0 = 1.470; c = 5; h = (y1 - y0) / c; return [shell([(y0 + h * i, r * .86, r * .86, 'joint'), (y0 + h * (i + .25), r, r, 'joint'), (y0 + h * (i + .75), r, r, 'joint'), (y0 + h * (i + 1), r * .86, r * .86, 'joint')], {'neck': .3 + .7 * min(i / 3, 1) if i < 4 else 1, 'chest': .7 - .7 * min(i / 3, 1) if i < 4 else 0} if i < 4 else {'neck': .5, 'head': .5}, (0, 0, -.018 + .003 * i), n=22, e=2.0) for i in range(c)]


def visor(at, rx, rz, half, a, w, mat='gem', up=.0, lift=.0, n=26, tilt=0.0):
    """A band of light around the front of a head."""
    q = np.linspace(-a, a, n); g = np.array([[V(*at) + V(math.sin(x) * (rx + up), e * half * math.sqrt(max(1 - (abs(x) / a) ** 6, .02)) + lift * abs(x) ** 2 + tilt * abs(x), math.cos(x) * (rz + up)) for x in q] for e in (-1, -.4, .4, 1)]); g[1:3] += (g[1:3] - V(*at)) * V(1, 0, 1) * .010; return [sheet(g, mat, w, False, lambda p: p * V(0, 1, 0) + V(0, 0, at[2]), 'Head', 80)]


# ------------------------------------------------ the heads

def round_head(y=1.695, r=.122):
    """The ball of the pawn."""
    w = {'head': 1}; c = V(0, y, .004); out = []; t = np.linspace(-1, 1, 25); prof = [(math.sqrt(max(1 - q * q, 0)) * r + 1e-4, q * r) for q in t]; out.append(lathe(prof, c, mat='panel', w=w, group='Head', n=48, smooth=60))
    out += [lathe([(r * 1.0, -.004), (r * 1.018, -.003), (r * 1.018, .003), (r * 1.0, .004)], c + Y * r * .62 * 0 + V(0, 0, 0), V(0, 1, -.0) if False else V(0, 1, 0), Z, 48, 'joint', w, group='Head')]
    out += visor(c + Y * .012, r * 1.022, r * 1.022, .036, 1.02, w, 'joint') + visor(c + Y * .012, r * 1.030, r * 1.030, .013, .84, w)
    for k in (-1, 1): out += drum(c + V(k * r * .985, .0, 0), X, .034, .016, w, 'panel', 'trim')
    out += [lathe([(.060, -r * .98), (.092, -r * .94), (.100, -r * .82), (.088, -r * .72)], c, mat='trim', w=w, group='Head', n=36), lathe([(.030, r * .955), (.034, r * 1.0), (.024, r * 1.06), (.001, r * 1.08)], c, mat='accent', w=w, group='Head', n=24)]
    for p in out: p.group = 'Head'
    return out


def horse_head(y=1.40, k=.52, nose=-.232):
    """A horse of metal, with a mane of fins and light in its eyes."""
    w = {'head': 1}; r = np.array([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], float); at = V(0, y, -.055)
    p = sculpt(lambda q: np.maximum(horse(q, False), np.maximum(.24 - q[..., 1], nose - q[..., 0] + (q[..., 1] - .62) * .35)), (-.42, .20, -.27), (.36, 1.1, .27), .0135, 'panel', w, 'Head')
    snout = sculpt(lambda q: np.maximum(horse(q) + .006, q[..., 0] - nose - (q[..., 1] - .62) * .35 - .02), (-.42, .45, -.12), (-.10, .80, .12), .0100, 'joint', w, 'Head'); out = [p, snout]
    for o in out: o.moved(r); o.moved(np.eye(3) * k); o.moved(np.eye(3), at)
    q = lambda x, yy, z: V(z * k, yy * k, -x * k) + at
    out.append(lathe([(.108, -.030), (.127, -.026), (.131, .0), (.127, .016), (.108, .020)], V(0, y + .255 * k, -.054), Y, Z, 44, 'trim', w, squash=.89, group='Head')); out.append(lathe([(.100, .018), (.1255, .022), (.1245, .034), (.100, .038)], V(0, y + .255 * k, -.054), Y, Z, 44, 'accent', w, squash=.89, group='Head'))
    for s in (-1, 1):
        out += [lathe([(.001, .010), (.012, .008), (.019, .0)], q(-.118, .800, s * .1000), V(s, .10, .45), Y, 18, 'gem', w, group='Head'), lathe([(.020, -.004), (.026, .004), (.022, .010), (.018, .004)], q(-.118, .800, s * .098), V(s, .10, .45), Y, 22, 'trim', w, group='Head')]
        out += drum(q(.03, .64, s * .125), X, .030, .012, w, 'accent', 'trim')
    back = [(-.02, .99), (.10, .955), (.20, .83), (.27, .645), (.295, .46), (.275, .32)]; t = np.linspace(0, 1, 9); kk = np.linspace(0, 1, 6)
    for i, s in enumerate(t):
        bx, by = np.interp(s, kk, [b[0] for b in back]), np.interp(s, kk, [b[1] for b in back]); d = unit(V(.62 + .5 * s, .80 - 1.0 * s, 0)); nn = V(-d[1], d[0], 0); long = .085 - .025 * abs(s - .4); a_ = V(bx, by, 0) - d * .055
        g = [[a_ + nn * e * .040 * (1 - .35 * v) + d * (long + .035) * v + nn * v * -.045 for e in (-1, 1)] for v in np.linspace(0, 1, 5)]; g = np.array(g)
        for z in (-1, 1): out.append(sheet(np.array([[q(m[0], m[1], z * .020 * (1 - .75 * i_ / 4)) for m in row] for i_, row in enumerate(g)]), 'accent', w, False, q(*a_[:2], -z * 1.0), 'Head', 30))
        edge = np.concatenate([g[:, 0], g[::-1, 1]]); wz = np.r_[np.linspace(1, .25, 5), np.linspace(.25, 1, 5)] * .020; out.append(sheet(np.array([[q(m[0], m[1], z * h) for z in (-1, 1)] for m, h in zip(edge, wz)]), 'trim', w, False, q(*(a_ + d * .03)[:2], 0), 'Head', 30))
    return out


def mitre_head(y=1.56):
    """A head like the bishop: its cut is the light by which it sees."""
    w = {'head': 1}; c = V(0, y, .004); out = []; h = .42; prof = []
    for q in np.linspace(0, 1, 26): wide = .088 + .036 * math.sin(min(q * 1.55, 1) * math.pi) ** .8; prof.append((max(wide * math.sqrt(max(1 - max(q - .25, 0) ** 2.3 / .75 ** 2.3, 0)), .002), h * q))
    P = np.array([[c + V(math.sin(u) * r * .94, yy, math.cos(u) * r) for u in np.arange(56) / 56 * 2 * math.pi - math.pi] for r, yy in prof]); pp = sheet(P, 'panel', w, True, lambda q: q * V(0, 1, 0), 'Head', 60); out.append(pp); yy = P[:, :, 1]
    def band(y0, y1, u0, u1, half, up, mat, n=26):
        """A slanted band on the surface."""
        t = np.linspace(0, 1, n); g = []
        for e in (-1, -.5, .5, 1):
            hh = half * np.sqrt(np.clip(1 - np.abs(t * 2 - 1) ** 6, .02, 1)); a, o = surface(P, yy, y + y0 + (y1 - y0) * t + e * hh, u0 + (u1 - u0) * t); g.append(a + o * (up + (.0015 if abs(e) < 1 else 0)))
        return sheet(np.array(g), mat, w, False, lambda q: q * V(0, 1, 0), 'Head', 80)
    out += [band(.120, .262, -.95, .98, .024, .002, 'joint'), band(.130, .252, -.80, .84, .0095, .005, 'gem')]
    out += [plate_ring(P, yy, y + .062, .010, .006, 'trim', w), plate_ring(P, yy, y + .036, .006, .003, 'joint', w), plate_ring(P, yy, y + .315, .004, .002, 'joint', w), ball((0, y + h + .012, .004), .021, 'trim', w, 18, 'Head'), lathe([(.050, -.012), (.082, -.010), (.092, .000), (.090, .014)], c, mat='joint', w=w, group='Head', n=36)]
    for k in (-1, 1): out += drum(c + V(k * .108, .105, -.010), X, .030, .012, w, 'accent', 'trim')
    for p in out: p.group = 'Head'
    return out


def turret(y=1.505, r=.128, high=.330):
    """A tower of steel with battlements and a slit of light."""
    w = {'head': 1}; c = V(0, y, .004); b_ = high * .72; prof = [(r * .80, -.004, 'joint'), (r * .98, .0, 'trim'), (r * 1.04, .006, 'trim'), (r * 1.04, .024, 'joint'), (r * .97, .027, 'joint'), (r * .97, .032, 'panel'), (r * .99, .036, 'panel'), (r * .95, b_ * .52, 'joint'), (r * .92, b_ * .53, 'joint'), (r * .92, b_ * .56, 'panel'), (r * .95, b_ * .57, 'panel'), (r * .94, b_ - .012, 'trim'), (r * 1.06, b_, 'trim'), (r * 1.06, b_ + .010, 'panel'), (r * 1.24, b_ + .026, 'panel'), (r * 1.24, b_ + .042, 'joint'), (r * .95, b_ + .042, 'joint'), (r * .92, b_ + .022, 'joint'), (.001, b_ + .022, 'joint')]
    out = [lathe([p[:2] for p in prof], c, mat='panel', w=w, group='Head', n=56, mats=[p[2] for p in prof[:-1]], smooth=28)]; n = 7
    for i in range(n):
        a0, a1 = (i + .20 - .5) / n * 2 * math.pi, (i + .80 - .5) / n * 2 * math.pi; a = np.linspace(a0, a1, 7); ring = lambda rr, yy: [c + V(rr * math.sin(x), yy, rr * math.cos(x)) for x in a]; o, q = r * 1.24, r * .96; y0, y1 = b_ + .040, high
        g = np.array([ring(o, y0), ring(o, y1 - .020), ring(o, y1 - .014), ring(o, y1 - .005), ring(o - .005, y1), ring(q + .005, y1), ring(q, y1 - .005), ring(q, y0)]); mid = g.mean((0, 1)); out.append(sheet(g, np.array(['panel', 'joint', 'accent', 'accent', 'accent', 'accent', 'panel'], object)[:, None].repeat(6, 1), w, False, mid, 'Head', 25))
        for e in (0, -1): k = g[:, e]; out.append(sheet(np.array([[k[0], k[7]], [k[1], k[6]], [k[4], k[5]]]), 'panel', w, False, mid, 'Head', 25))
    v = c + Y * b_ * .76; out += visor(v, r * .953, r * .953, .026, 1.05, w, 'joint') + visor(v, r * .962, r * .962, .0095, .88, w); out += [lathe([(.001, .006), (.006, .005), (.008, 0)], c + V(math.sin(a) * r * .972, b_ * .30, math.cos(a) * r * .972), V(math.sin(a), 0, math.cos(a)), Y, 10, 'trim', w, group='Head') for a in np.arange(14) / 14 * 2 * math.pi]
    for k in (-1, 1): out += drum(c + V(k * r * .95, b_ * .76, -.012), X, .032, .016, w, 'accent', 'trim')
    for p in out: p.group = 'Head'
    return out


def face_plate(y=1.665, female=False, w={'head': 1}):
    """A smooth face without a mouth, for the queen and the king."""
    c = V(0, y, .0); kx, kz = (.080, .098) if female else (.090, .106)
    out = [shell([(-.130, .030, .034, 'joint', .030), (-.122, .044, .046, 'panel', .034), (-.090, kx * .74, kz * .74, 'panel', .016), (-.040, kx * .97, kz * .97, 'panel', .006), (.010, kx * 1.02, kz * 1.03, 'panel', .002), (.050, kx * 1.0, kz * 1.02, 'panel', .0), (.095, kx * .84, kz * .88, 'panel', -.004), (.125, kx * .52, kz * .58, 'panel', -.006), (.138, .001, .001, 'panel', -.006)], w, c, n=44, e=2.2, smooth=60)]
    q = c + V(0, .010, .003); out += visor(q, kx * 1.02, kz * 1.02, .024, 1.06, w, 'joint', up=.002, tilt=-.004)
    for k in (-1, 1):
        a = np.linspace(.17, .74, 12); t = (a - a[0]) / (a[-1] - a[0]); g = np.array([[q + V(k * math.sin(x) * (kx * 1.02 + .006), .001 + e * (.0105 if e > 0 else .0085) * math.sin(math.pi * (.08 + .84 * y)) ** .5 + .006 * y, math.cos(x) * (kz * 1.02 + .006)) for x, y in zip(a, t)] for e in (-1, 0, 1)]); g[1] += unit((g[1] - q) * V(1, 0, 1)) * .0012; out.append(sheet(g, 'gem', w, False, lambda p: p * V(0, 1, 0), 'Head', 80))
    out += [tube([c + V(k * kx * .30, -.030, kz * .985 + .004), c + V(k * kx * .42, -.075, kz * .82), c + V(k * kx * .25, -.108, kz * .62 + .012)], .0032, 'joint', w, 6) for k in (-1, 1)]
    for k in (-1, 1): out += drum(c + V(k * kx * 1.0, -.002, -.006), X, .028, .014, w, 'accent', 'trim')
    for p in out: p.group = 'Head'
    return out


# ------------------------------------------------ weapons

def lance():
    out = [tube([(0, y, 0) for y in np.linspace(-.74, .92, 8)], .0145, 'joint', None, 12, up=Z)] + [lathe([(.014, y - h), (.022, y - h + .006), (.022, y + h - .006), (.014, y + h)], mat=m, n=16) for y, h, m in ((0, .085, 'accent'), (.55, .020, 'trim'), (.86, .050, 'panel'), (-.40, .020, 'trim'), (-.72, .040, 'panel'))]
    out.append(blade(.36, .060, .26, .020, .93, 2.0)); out += [tube([(k * .020, .90, 0), (k * .044, .95, 0), (k * .040, 1.03, 0)], [.007, .008, .003], 'trim', None, 8, up=Z) for k in (-1, 1)]; out.append(crystal((0, .925, 0), .024, .030)); return out


def saber(long=.90, r=.0125, guard=.060):
    """A sword whose blade is light."""
    out = [lathe([(.001, .085 + long), (r * .55, .080 + long), (r * .95, .055 + long), (r, .02 + long), (r, .085), (.001, .085)], mat='gem', n=14, smooth=60), lathe([(.001, -.150), (.018, -.148), (.021, -.140), (.021, -.120), (.0165, -.115), (.0165, -.050), (.0200, -.046), (.0200, .030), (.026, .036), (.026, .060), (.019, .070), (.021, .092), (.015, .094), (.013, .080)], mats=['trim', 'trim', 'trim', 'joint', 'joint', 'joint', 'panel', 'joint', 'trim', 'trim', 'panel', 'trim', 'joint'], n=22)]
    out += [lathe([(.0165, y - .004), (.0195, y - .003), (.0195, y + .003), (.0165, y + .004)], mat='accent', n=18) for y in (-.105, -.090, -.075, -.060)] + [tube([(k * .018, .048, 0), (k * guard, .056, 0), (k * (guard + .010), .078, 0)], [.011, .010, .004], 'trim', None, 10, up=Z) for k in (-1, 1)]; return out


def hammer(long=.72):
    """A heavy hammer with a piston."""
    out = [tube([(0, y, 0) for y in np.linspace(-.46, long + .02, 9)], .0175, 'joint', None, 12, up=Z), lathe([(.018, -.13), (.024, -.12), (.024, .13), (.018, .14)], mat='accent', n=18), lathe([(.001, -.52), (.022, -.51), (.026, -.48), (.018, -.45)], mat='trim', n=16), lathe([(.018, long - .15), (.030, long - .14), (.032, long - .08), (.024, long - .07)], mat='trim', n=18)]
    c = V(0, long, 0); out.append(shell([(-.150, .062, .062, 'joint'), (-.140, .072, .072, 'panel'), (-.098, .072, .072, 'panel'), *seam(-.085, .070, .070, 'joint'), (-.070, .054, .054, 'joint'), (-.045, .054, .054, 'accent'), (-.038, .062, .062, 'accent'), (.038, .062, .062, 'joint'), (.045, .054, .054, 'joint'), (.070, .054, .054, 'panel'), *seam(.085, .070, .070, 'panel'), (.140, .072, .072, 'panel'), (.150, .062, .062, 'joint')], None, c, X, Y, 32, 4)); out += [shell([(0, .062, .062, 'joint'), (.001, .001, .001, 'joint')], None, c + X * k * .1495, X * k, Y, 32, 4) for k in (-1, 1)]
    out += lamp(c + V(0, 0, .0625), .024, None, Z) + lamp(c - V(0, 0, .0625), .024, None, -Z) + [tube([c + V(k * .10, s * .040, s2 * .076) for k in (-1, 1)], .007, 'trim', None, 8, up=Z) for s in (-1, 1) for s2 in (-1, 1)]; return out


def antenna():
    """The staff of the bishop: rings around the stone."""
    out = [tube([(0, y, 0) for y in np.linspace(-1.02, .54, 9)], .0140, 'joint', None, 12, up=Z)] + [lathe([(.014, y - h), (.022, y - h + .006), (.022, y + h - .006), (.014, y + h)], mat=m, n=16) for y, h, m in ((0, .095, 'accent'), (.36, .020, 'trim'), (.53, .040, 'panel'), (-.50, .020, 'trim'), (-1.0, .045, 'panel'))]; c = V(0, .690, 0)
    for r, tilt, m, th in ((.105, .0, 'panel', .0095), (.080, 1.05, 'trim', .0065), (.080, -1.05, 'trim', .0065)): a = np.linspace(0, 2 * math.pi, 40); g = np.stack([r * np.cos(a), r * np.sin(a), 0 * a], 1) @ turn(Y, tilt).T; out.append(tube(c + g, th, m, None, 10, up=(.1, .2, 1), caps=False))
    out += [crystal(c, .040, .052)] + [tube([V(0, .565, 0), V(0, .590, 0)], .012, 'trim', None, 10, up=Z)]; return out


def orb(long=.62):
    """The staff of the queen: claws that hold the stone in the air."""
    out = [tube([(0, y, 0) for y in np.linspace(-.42, long, 8)], .0120, 'joint', None, 12, up=Z), lathe([(.001, -.47), (.020, -.46), (.022, -.42), (.012, -.41)], mat='trim', n=14)] + [lathe([(.012, y - h), (.020, y - h + .006), (.020, y + h - .006), (.012, y + h)], mat=m, n=16) for y, h, m in ((0, .085, 'accent'), (.30, .016, 'trim'), (long - .05, .040, 'panel'))] + [crystal((0, long + .125, 0), .040, .075, 8), lathe([(.012, long - .012), (.036, long + .004), (.036, long + .014), (.012, long + .022)], mat='trim', n=20)]
    for i in range(4):
        a = i / 4 * 2 * math.pi; d = V(math.cos(a), 0, math.sin(a)); out.append(tube([d * r + Y * (long + y) for r, y in ((.026, .010), (.066, .050), (.078, .115), (.060, .180), (.040, .215))], [.010, .010, .009, .007, .002], 'panel', None, 8, up=Y + d * .1)); out.append(ball(d * .078 + Y * (long + .115), .0105, 'trim', None, 10))
    return out


# ------------------------------------------------ the figures

def hands(b, female=False): return bare(b, lambda n, c: np.char.startswith(n, 'hand') & (np.abs(c[:, 0]) > .66), 'joint', name='Superhero' if female else 'SuperHero')


def frame(f, big=1.0, thin=1.0, pads=1.0, deep=1.0, pack=True): return torso(f, big, deep, pack=pack) + pelvis(f, big) + both(arm(f, big, thin, pads) + leg(f, big, thin))


def pawn():
    b = body(); f = fit(b); return b, frame(f, .94, .90, .82) + hands(b) + neck_(f) + round_head() + held(f, 'r', lance())


def knight():
    b = body(); f = fit(b); return b, frame(f, 1.0, 1.0, 1.05, pack=False) + hands(b) + neck_(f, .055, 1.56) + horse_head() + cape(width=.40, bottom=.42, flare=.74, folds=5, clasp=False, z=-.175) + held(f, 'r', saber())


def panels(f, count=8, y0=1.04, low=.055, wide=.36, rows_=4, mat='panel'):
    """A gown of plates that hang below each other."""
    out = []
    for r in range(rows_):
        a, b = y0 - (y0 - low) * r / rows_, y0 - (y0 - low) * (r + 1.10) / rows_
        for i in range(count):
            mid = (i + .5 * (r % 2)) / count * 360; k = np.linspace(mid - 180 / count + 1.4, mid + 180 / count - 1.4, 7) * RAD; s, h, e = rows(4, a - b, .010); g = []
            for q, hh in zip(s, h):
                y = a + (b - a) * q; t = (y0 - y) / (y0 - low); rr = .130 + (wide - .130) * max(t, 0) ** .80 + .012 * q + .002 * hh; g.append([(rr * math.sin(x), max(y, low), -.015 + rr * math.cos(x) * .94) for x in k])
            cell = np.array([['trim' if m_ else ('accent' if (r + i) % 4 == 0 and mat == 'panel' else mat)] * 6 for m_ in (e[:-1] & e[1:])], object); g = np.array(g); out += [sheet(g, cell, skirt, False, lambda p: p * V(0, 1, 0), smooth=40), sheet(g * V(.965, 1, .965), 'joint', skirt, False, lambda p: p * V(0, 1, 0), smooth=40).flip()]
    return out


def bishop():
    b = body(r=1, l=.35); f = fit(b); out = torso(f, .92) + pelvis(f, .95, False) + both(arm(f, .92, .90, .90)) + hands(b) + neck_(f, .050, 1.57) + mitre_head() + panels(f)
    return b, out + held(f, 'r', antenna())


def rook():
    b = body(); f = fit(b); return b, frame(f, 1.20, 1.04, 1.18, 1.14) + hands(b) + neck_(f, .070, 1.53) + turret() + held(f, 'r', hammer())


def rays(y=1.745, r=.096, high=.150, count=9, w={'head': 1}):
    """The points of the queen's crown, as antennas with lights."""
    c = V(0, y, .0); out = [lathe([(r - .006, -.016), (r + .006, -.014), (r + .009, .0), (r + .006, .014), (r - .006, .016)], c, mat='trim', w=w, group='Crown', n=48, squash=.92)]
    for i in range(count):
        a = i / count * 2 * math.pi; d = V(math.sin(a) * .92, 0, math.cos(a)); h = high * (1.0 if i % 1 == 0 else .7); s = V(math.cos(a), 0, -math.sin(a)); g = []
        for q in np.linspace(0, 1, 6): half = .021 * (1 - q) ** .8 + .003; m = c + d * (r + .040 * q ** 1.3) + Y * (.010 + h * .86 * q); g.append([m - s * half, m + d * .006 * (1 - q), m + s * half, m - d * .006 * (1 - q)])
        p = sheet(g, 'panel' if i % 2 else 'trim', w, True, None, 'Crown', 30); f = p.f; mid = np.array(g).mean(1)[np.repeat(np.arange(5), 4)]; nn = np.cross(p.v[f[:, 1]] - p.v[f[:, 0]], p.v[f[:, 3]] - p.v[f[:, 0]]); out.append(p if (nn * (p.v[f].mean(1) - mid)).sum() > 0 else p.flip()); out.append(ball(c + d * (r + .042) + Y * (.012 + h * .88), .0105, 'gem', w, 10, 'Crown'))
    return out


def queen():
    b = body('base/Superhero_Female_FullBody.gltf', l=.35); f = fit(b, True); out = torso(f, .80, .86) + pelvis(f, .80, False) + both(arm(f, .80, .84, .84)) + hands(b, True) + neck_(f, .038) + face_plate(1.660, True) + rays()
    out += panels(f, 9, wide=.355, low=.05, y0=1.03) + collar(f, 'panel')
    return b, out + held(f, 'r', orb())


def king():
    b = body(); f = fit(b); out = frame(f, 1.08, 1.02, 1.12, 1.05, pack=False) + hands(b) + neck_(f, .055) + face_plate(1.672) + cape(width=.50, bottom=.05, flare=1.08, sweep=.34, mat='accent', z=-.185)
    c = circlet(1.755, .100, .085, 8, lean=.26, pearl=.009); w = {'head': 1}; top = V(0, 1.872, .004)
    c += [lathe([(.096, .010), (.099, .045), (.082, .085), (.045, .108), (.001, .114)], (0, 1.757, .004), mat='panel', w=w, group='Crown', n=32, squash=.92), ball(top, .020, 'trim', w, 16, 'Crown'), tube([top + Y * k for k in (.01, .094)], .0105, 'gem', w, 8, 'Crown', up=Z), tube([top + Y * .060 + X * k for k in (-.036, .036)], .0105, 'gem', w, 8, 'Crown', up=Z)]
    return b, out + c + held(f, 'r', saber(1.06, .0150, .085))
