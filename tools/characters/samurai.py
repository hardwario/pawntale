# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The samurai: armour of lacquered plates that silk cords hold together. Each wears its own chess piece."""
from cast import *

IDLE = {'pawn': [(0, 'one/Idle_Loop', 0), (2.5, 'one/Idle_Loop', 2.5)], 'knight': [(0, 'one/Idle_Loop', 0), (2.5, 'one/Idle_Loop', 2.5)]}

SIDE = {
    'white': dict(cloth=(.76, .73, .66), lacquer=(.78, .75, .68), hair=(.02, .015, .014), stone=(.55, .53, .49), wood=(.16, .07, .03), felt=(.012, .012, .015)),
    'black': dict(cloth=(.030, .026, .030), wood=(.030, .014, .010), felt=(.010, .009, .011)),
}


# ------------------------------------------------ pieces of armour

def laced(limb, t0, t1, count, off, w, over=.22, u0=-180, u1=180, tw=.008, m=48, **k):
    """Rows of plates. The cords cover all but the upper and lower edge of each."""
    long = (t1 - t0) / count; out = []
    for i in range(count):
        a, b = t0 + i * long, t0 + (i + 1 + over) * long; wi = w(i) if callable(w) and w.__name__ == 'by_row' else w
        out.append(plate(limb, a, b, (lambda i: lambda s, u, t: off((i + s) / count, u, t) + .007 * s)(i), wi, u0, u1, mat='lace', edge='lacquer', tw=tw, bead=.002, n=4, m=m, **k))
    return out


def breast(f, off=.016, rows_=4, belly=.0):
    """The part around the body: two smooth plates on top, rows below."""
    out = laced(f.torso, .06, .30, rows_, lambda s, u, t: off + .004 + belly * bump(u, 0, 1.0), trunk, m=52)
    top = lambda u: .47 - .045 * bump(np.abs(u), 0, .50) + .012 * bump(np.abs(u), 1.5, .5)
    out.append(plate(f.torso, .285, top, lambda s, u, t: off + .014 * step(0, .4, s) * bump(u, 0, .9), trunk, n=10, m=52, mat='lacquer', edge='trim', tw=.012))
    # The straps with their toggles.
    for k in (-1, 1): out += [tube([(k * .085, 1.40, .118), (k * .098, 1.455, .092), (k * .105, 1.49, .035)], .010, 'lace', {'chest': 1}, 8, up=X), ball((k * .087, 1.405, .128), .013, 'trim', {'chest': 1}, 10, stretch=(1.5, .8, .8))]
    return out


def sode(f, wide=.27, long=.25, count=6, up=.082, w=None):
    """The large shields on the shoulders. In the T-pose they lie on the arm."""
    at = f.at['upperarm.l']; w = w or {'upperarm.l': .70, 'shoulder.l': .30}; out = []; each = long / count; x0 = at[0] - .035
    for i in range(count):
        s, hs, es = rows(3, each * 1.22, .007); u, hu, eu = rows(12, wide, .007); S, U = np.meshgrid(s, u * 2 - 1, indexing='ij'); a = (i + S * 1.22) * each
        x = x0 + a; z = at[2] + U * wide / 2 * (1 + .10 * a / long); y = at[1] + up + .010 * (i * .0) + .008 * S - .055 * U ** 2 - .040 * step(.02, 0, a / long) + np.maximum(hs[:, None], hu[None]) * .002 - .10 * (a / long) ** 2 * .35
        cell = np.where((es[:-1] & es[1:])[:, None] | (eu[:-1] & eu[1:])[None], 'lacquer', 'lace').astype(object); P = np.stack([x, y, z], -1); inside = V(at[0] + .1, at[1] - 3, at[2])
        out.append(sheet(P, cell, w, False, inside, smooth=40)); Q = P - V(0, .008, 0); q = sheet(Q, 'dark', w, False, inside, smooth=40); out.append(q.flip())
    # The upper plate is of gold and lacquer.
    s, hs, es = rows(4, .055, .008); u, hu, eu = rows(12, wide, .008); S, U = np.meshgrid(s, u * 2 - 1, indexing='ij'); x = x0 - .045 + S * .060; z = at[2] + U * wide / 2; y = at[1] + up + .012 - .055 * U ** 2 - .035 * (1 - S) ** 2 + np.maximum(hs[:, None], hu[None]) * .003
    cell = np.where((es[:-1] & es[1:])[:, None] | (eu[:-1] & eu[1:])[None], 'trim', 'lacquer').astype(object); out.append(sheet(np.stack([x, y, z], -1), cell, w, False, V(at[0] + .1, at[1] - 3, at[2]), smooth=40))
    return out


def kote(f):
    """Arms: a narrow sleeve, splints on the lower arm, and a plate on the back of the hand."""
    L = f.at['hand.l'][0] - f.at['upperarm.l'][0]; a = f.arm.a[0] - f.at['upperarm.l'][0]; e = f.lower.long
    w = lambda v: (lambda x: {'shoulder.l': 1 - step(.0, .06, x), 'upperarm.l': step(0, .06, x) * (1 - step(L / 2 - .05, L / 2 + .05, x)), 'lowerarm.l': step(L / 2 - .05, L / 2 + .05, x)})(v[:, 0] - f.at['upperarm.l'][0])
    out = [plate(f.arm, -.02 - a + .04, L - a - .01, lambda s, u, t: .012 + .012 * bump(s, .30, .18) + .003 * np.cos(u * 5 + s * 9), w, n=16, m=36, mat='cloth', edge='cloth', tw=.01, lip=.01)]
    out += [plate(f.lower, .045, e - .010, lambda s, u, t: .019 + .003 * (1 - s), {'lowerarm.l': 1}, k - 17, k + 17, mat='lacquer', edge='trim', n=8, m=8, tw=.006, bead=.002, lip=.008) for k in (-108, -72, -36, 0, 36, 72, 108)]
    out += [plate(f.lower, t - .008, t + .008, lambda s, u, t: .024, {'lowerarm.l': 1}, n=2, m=28, mat='lace', edge='lace', tw=.004, bead=.002) for t in (.085, e - .055)]
    out.append(plate(f.lower, e - .004, e + .095, lambda s, u, t: .010 + .010 * bump(s, .3, .4), {'hand.l': 1}, -72, 72, n=6, m=16, mat='lacquer', edge='trim', tw=.008, bead=.002)); return out


def skirts(f, count=7, y0=1.045, y1=.76, flare=.115, rows_=5, off=.036):
    """Hanging panels of laced plates around the hips."""
    out = []
    for i in range(count):
        mid = (i + .5) / count * 360 - 180 + 180 / count * (count % 2 == 0); half = 180 / count - 1.2; mid = (mid + 180) % 360 - 180; k = mid * RAD
        a, b = (mid - half), (mid + half)
        out += laced(f.hips, 1.10 - y0, 1.10 - y1, rows_, lambda s, u, t: off + flare * s ** 1.15, skirt, u0=a, u1=b, m=12, tw=.007)
    return out


def hakama(f, end=.10, wide=.046, mat='cloth'):
    """Wide trousers, tied below the knee."""
    L = f.thigh.long; out = [plate(f.thigh, -.02, L + end, lambda s, u, t: .016 + wide * bump(s, .66, .26) + .018 * bump(s, .86, .12) * (1 + .25 * np.cos(u * 6 + s * 2)) + .010 * np.cos(u * 9) * step(.1, .5, s) * step(1, .85, s),
        lambda v: (lambda k: {'upperleg.l': 1 - k, 'lowerleg.l': k})(step(f.at['lowerleg.l'][1] + .07, f.at['lowerleg.l'][1] - .07, v[:, 1])), n=20, m=44, mat=mat, edge=mat, tw=.012, bead=.003, lip=.02, smooth=70)]
    return out


def suneate(f, splints=True, mat='lacquer'):
    """Shin guards with cords."""
    L = f.shin.long; w = {'lowerleg.l': 1}
    out = [plate(f.shin, -.02, L - .015, lambda s, u, t: .008, w, n=12, m=30, mat='cloth', edge='cloth', tw=.01)]
    out += [plate(f.shin, .055, L - .035, lambda s, u, t: .017 + .006 * bump(s, .3, .3), w, k - 19, k + 19, mat=mat, edge='trim', n=9, m=8, tw=.006, bead=.002, lip=.008) for k in (-84, -42, 0, 42, 84)]
    out.append(plate(f.shin, .034, .110, lambda s, u, t: .024 + .012 * bump(u, 0, .6) * bump(s, .45, .35), {'lowerleg.l': 1}, -78, 78, mat=mat, edge='trim', n=8, m=22, tw=.008))
    out += [plate(f.shin, t - .009, t + .009, lambda s, u, t: .027, w, n=2, m=28, mat='lace', edge='lace', tw=.004, bead=.002) for t in (.11, L - .075)]; return out


def shoes(f, mat='cloth', sole='wood'):
    """Socks with sandals of straw."""
    flat = lambda p: np.stack([p[..., 0], np.maximum(p[..., 1], .014), p[..., 2]], -1); w = lambda v: {'foot.l': step(.085, .035, v[:, 2]), 'toes.l': step(.035, .085, v[:, 2])}
    out = [plate(f.foot, .0, .318, lambda s, u, t: .012 + .004 * step(.6, .9, s) - .020 * np.maximum(s - .80, 0) ** 1.4, w, n=20, m=30, mat=mat, edge=mat, tw=.008, bead=.001, lip=.14, pull=flat, smooth=70)]
    x = f.at['foot.l'][0] + .006; a = np.arange(28) / 28 * 2 * math.pi; ring = lambda k, y: np.stack([x + .058 * k * np.sin(a), np.full(28, y), .015 + (.165 + .0) * k * np.cos(a)], -1)
    P = np.stack([ring(.01, .001), ring(.96, .001), ring(1, .006), ring(1, .016), ring(.96, .020), ring(.01, .020)]); out.append(sheet(P, sole, w, True, V(x, .01, .015), smooth=40))
    out += [plate(f.foot, t - .008, t + .008, lambda s, u, t: .014, w, -150, 150, n=2, m=22, mat='lace', edge='lace', tw=.004, bead=.0025, pull=flat) for t in (.115, .235)]; return out


def obi(f, y=1.06, h=.055, mat='accent', knot=True):
    t = 1.10 - y; out = [plate(f.hips, t - h / 2, t + h / 2, lambda s, u, t: .032 + .004 * np.sin(s * 9), {'hips': 1}, n=6, m=48, mat=mat, edge=mat, tw=.008, bead=.002)]; r = float(f.hips.thick(t, 0.0)) + .036; at = V(0, y, f.hips.a[2] + r)
    if knot:
        out.append(ball(at + Z * .006, .020, mat, {'hips': 1}, 14, stretch=(1.3, 1, .8)))
        for k in (-1, 1):
            out.append(tube([at + V(k * q * .075, .012 * math.sin(q * 3), .010 * (1 - q)) for q in np.linspace(.1, 1, 8)], [.010, .016, .020, .022, .022, .020, .015, .006], mat, {'hips': 1}, 10, flat=.55)); out.append(sheet([[at + V(k * (.012 + .030 * t_) + d * .017, -.010 - .20 * t_, .010 + .030 * t_) for d in (-1, 0, 1)] for t_ in np.linspace(0, 1, 7)], mat, skirt, False, V(0, 1, -5), smooth=70))
    return out


def scabbard(f, long=.62, at=(.165, 1.03, .06), bend=.05):
    t = np.linspace(0, 1, 14); path = [V(*at) + V(.17, -.76, -.44) * q * long + Y * bend * 4 * q * (1 - q) * -.6 for q in t]; w = {'hips': 1}; out = [tube(path, .0165, 'lacquer', w, 12, flat=1.5), ball(path[0], .021, 'trim', w, 12), ball(path[-1], .020, 'trim', w, 12)]
    out += [tube([path[i], path[i + 1]], .0205, 'trim', w, 12, flat=1.45) for i in (3, 5)]; return out


# ------------------------------------------------ helmets

def kabuto(y=1.728, neck=5, wide=.112, deep=.128, high=.160, ribs=16, flare=.110, low=1.545, ears=True, mat='lacquer', w={'head': 1}):
    """The helmet: a ribbed bowl, a brim, and rows of plates that protect the neck."""
    n, m = 14, 96; s = np.linspace(0, 1, n + 1); u = np.arange(m) / m * 2 * math.pi - math.pi; S, U = np.meshgrid(s, u, indexing='ij'); c = V(0, y, .004)
    up = np.sin(S * math.pi / 2); r = 1 / np.sqrt((np.cos(U) / deep) ** 2 + (np.sin(U) / wide) ** 2) * np.maximum(np.cos(S * math.pi / 2), .02) ** .62; rib = np.abs(np.cos(U * ribs / 2)) ** 26; r = r + .0045 * rib * step(.99, .8, S)
    P = np.stack([r * np.sin(U), y + high * up, .004 + r * np.cos(U)], -1); mid = .5 * (U[:-1] + U[1:]); cell = np.where(np.abs(np.cos(mid * ribs / 2)) > .985, 'trim', mat).astype(object); cell = np.where(np.roll(np.abs(np.cos((mid + math.pi / m) * ribs / 2)) > .97, 0), 'trim', cell)
    out = [sheet(P, cell, w, True, lambda q: q * V(0, 1, 0), 'Head', 34)]
    out.append(lathe([(.001, .034), (.010, .030), (.016, .018), (.030, .010), (.034, .002), (.030, -.004)], c + Y * (high - .004), mat='trim', w=w, group='Head', n=24))
    # The band around the bowl and the brim over the eyes.
    ring = lambda r0, y0, a0, a1, n_=40: np.stack([(1 / np.sqrt((np.cos(a) / (deep + r0)) ** 2 + (np.sin(a) / (wide + r0)) ** 2)) * V(math.sin(a), 0, math.cos(a)) + V(0, y + y0, .004) for a in np.linspace(a0, a1, n_)])
    out.append(sheet(np.stack([ring(.0005, -.004, -math.pi, math.pi * .95), ring(.006, -.002, -math.pi, math.pi * .95), ring(.006, .014, -math.pi, math.pi * .95), ring(.0, .018, -math.pi, math.pi * .95)]), 'trim', w, True, lambda q: q * V(0, 1, 0), 'Head', 40))
    brim = [ring(.003, .010, -1.15, 1.15, 26), ring(.030, -.004, -1.10, 1.10, 26), ring(.054, -.020, -1.02, 1.02, 26), ring(.058, -.022, -1.0, 1.0, 26), ring(.054, -.026, -1.02, 1.02, 26), ring(.003, -.004, -1.15, 1.15, 26)]
    out.append(sheet(np.stack(brim), np.array([mat, mat, 'trim', 'trim', 'dark'], object)[:, None].repeat(25, 1), w, False, V(0, y - .1, -.3), 'Head', 34))
    a0 = 62 * RAD
    for i in range(neck):
        k0, k1 = i / neck, (i + 1.25) / neck; a = np.linspace(a0, 2 * math.pi - a0, 45); s_, hs, es = rows(4, .05, .007); u_, hu, eu = rows(44, .7, .007); A, SS = np.meshgrid(a0 + u_ * (2 * math.pi - 2 * a0), s_, indexing='xy'); k = k0 + (k1 - k0) * SS
        rr = .008 + flare * k ** 1.15 + .006 * SS + np.maximum(hs[:, None], hu[None]) * .002; e = 1 / np.sqrt((np.cos(A) / (deep + rr)) ** 2 + (np.sin(A) / (wide + rr)) ** 2); yy = y - .004 - (y - low) * k ** .92
        g = np.stack([e * np.sin(A), yy, .004 + e * np.cos(A)], -1); cell = np.where((es[:-1] & es[1:])[:, None] | (eu[:-1] & eu[1:])[None], 'lacquer', 'lace').astype(object); out.append(sheet(g, cell, w, False, lambda q: q * V(0, 1, 0), 'Head', 40))
        inner = g * V(.965, 1, .965); out.append(sheet(inner, 'dark', w, False, lambda q: q * V(0, 1, 0), 'Head', 40).flip())
    if ears:
        # The upper row turns outwards at the temples, with a golden sign.
        for k in (-1, 1):
            t = np.linspace(0, 1, 7); v = np.linspace(-1, 1, 7); T, Q = np.meshgrid(t, v, indexing='ij'); base = V(k * .107, y - .028, .072); P = base + np.stack([k * (.012 + .066 * T + .010 * T * T), Q * (.032 + .008 * T) + .012 * T, .016 * np.sin(T * 2.6) - .035 * T], -1)
            f_ = sheet(P, 'lacquer', w, False, V(k * .1, y, -3), 'Head', 50); out.append(f_); out.append(sheet(P - V(0, 0, .007), 'dark', w, False, V(k * .1, y, -3), 'Head', 50).flip()); out.append(tube(np.concatenate([P[:, 0], P[-1, 1:-1], P[::-1, -1]]), .0038, 'trim', w, 6, 'Head')); out.append(lathe([(.001, .006), (.013, .005), (.016, .0)], P[3, 3] + V(0, 0, .002), V(k * .35, 0, 1), Y, 16, 'trim', w, group='Head'))
    return out


def mempo(f, mat='lacquer', beard_=True):
    """The mask that covers the lower half of the face, and the throat guard below it."""
    w = {'head': 1}; a = 1.70 - 1.50
    out = [plate(f.head, lambda u: .062 + .030 * bump(u, 0, .7), lambda u: a - .010 - .024 * bump(u, 0, .30) * -1 - .008 * np.abs(u), lambda s, u, t: .009 + .010 * bump(u, 0, .25) * bump(s, .78, .25) + .006 * bump(np.abs(u), .75, .3) * bump(s, .6, .2) + .010 * bump(u, 0, .4) * bump(s, .12, .16), w, -82, 82, n=16, m=36, mat=mat, edge='trim', tw=.007, bead=.002, group='Head')]
    p = f.head; q = lambda t, u, o: p.point(t, u, p.thick(t, u) + o)
    out.append(sheet(np.stack([[q(.138 - .004 * abs(x) * 0 + d, x, .016) for x in np.linspace(-.27, .27, 9)] for d in (-.006, .006)]), 'void', w, False, V(0, 1.64, 0), 'Head', 80))
    if beard_:
        for k in (-1, 1): out.append(tube([q(.150 - .020 * t - .020 * t * t, k * (.06 + .50 * t), .020 + .012 * t) for t in np.linspace(0, 1, 9)], [.007, .009, .010, .010, .009, .008, .006, .004, .002], 'whitehair' if mat != 'lacquer' else 'hair', w, 8, 'Head', flat=.6))
    out += laced(f.neck, -.035, .085, 3, lambda s, u, t: .062 - .032 * s, {'neck': .5, 'chest': .5}, u0=-100, u1=100, m=26); return out[:-3] + [p_ for p_ in out[-3:]]


def horns(y=1.80, z=.128, wide=.17, high=.26, mat='trim', group='Crown', w={'head': 1}):
    """The golden horns of a great lord."""
    out = []
    for k in (-1, 1):
        t = np.linspace(0, 1, 16); x = k * (.018 + wide * np.sin(t * 1.9) ** 1.1 * (1 - .20 * t)); yy = y - .02 + high * t ** 1.15; half = .020 * np.sin(np.clip(t * 1.05 + .16, 0, 1) * math.pi) ** .6 + .006; half = half * (1 + .55 * bump(t, .80, .13)); d = unit(np.gradient(np.stack([x, yy], 1), axis=0)); nrm = np.stack([-d[:, 1], d[:, 0]], 1)
        P = np.array([[(x[i] + nrm[i, 0] * h * q, yy[i] + nrm[i, 1] * h * q, z + .020 * t[i] + e) for q, e in ((-1, 0), (0, .005), (1, 0), (0, -.005))] for i, h in enumerate(half)]); p = sheet(P, mat, w, True, None, group, 30); mid = P.mean(1)[np.repeat(np.arange(15), 4)]; f = p.f; nn = np.cross(p.v[f[:, 1]] - p.v[f[:, 0]], p.v[f[:, 3]] - p.v[f[:, 0]]); out.append(p if (nn * (p.v[f].mean(1) - mid)).sum() > 0 else p.flip())
    return out


def jingasa(y=1.755, r=.205, high=.120):
    """The hat of a foot soldier, with the ball of the pawn."""
    c = (0, y, .006); k = dict(w={'head': 1}, group='Head', n=44); prof = [(r, -.018), (r * .72, .012), (r * .45, high * .52), (r * .20, high * .86), (.022, high)]
    out = [lathe(prof, c, mat='lacquer', smooth=50, **k), lathe([(.022, high - .012), (r * .45, high * .45), (r * .72, .002), (r, -.024)], c, mat='dark', smooth=50, **k), lathe([(r - .003, -.027), (r + .005, -.024), (r + .005, -.016), (r - .003, -.013)], c, mat='trim', **k)]
    out += [lathe([(.026, high - .004), (.036, high + .004), (.026, high + .014), (.018, high + .020)], c, mat='trim', **k), ball((0, y + high + .058, .006), .044, 'lacquer', {'head': 1}, 24, 'Head')]
    sign = lathe([(.001, .003), (.024, .003), (.028, .0)], (0, y + .028, .006 + r * .66), (0, .92, .40), Y, 24, 'trim', {'head': 1}, group='Head'); out.append(sign)
    for q in (-1, 1): out.append(tube([(q * .098, y - .005, .020), (q * .090, 1.64, .045), (q * .045, 1.585, .085), (0, 1.575, .098)], .0055, 'lace', {'head': 1}, 6, 'Head'))
    return out


# ------------------------------------------------ weapons

def katana(long=.88, wide=.034, bend=.050, grip=.17, guard=.042):
    t = np.r_[np.linspace(0, .93, 14), .97, 1.0]; y = .055 + long * t; x = -bend * t ** 2; half = wide / 2 * np.where(t < .93, 1 - .22 * t, .795 * np.sqrt(np.maximum((1 - t) / .07, 0)) + .012)
    prof = ((-1, 0), (-.72, .62), (.25, 1.0), (.95, .55), (.95, -.55), (.25, -1.0), (-.72, -.62))
    P = np.array([[(x[i] - q * half[i] * (1 if q < 0 or t[i] < .93 else 1) , y[i], e * .0042 * (1 if t[i] < .95 else .5)) for q, e in prof] for i in range(len(t))]); p = sheet(P, 'blade', None, True, None, smooth=20); mid = P.mean(1)[np.repeat(np.arange(len(t) - 1), len(prof))]; f = p.f; nn = np.cross(p.v[f[:, 1]] - p.v[f[:, 0]], p.v[f[:, 3]] - p.v[f[:, 0]])
    out = [p if (nn * (p.v[f].mean(1) - mid)).sum() > 0 else p.flip()]
    out += [lathe([(.010, -.005), (guard, -.005), (guard + .004, 0), (guard, .005), (.010, .005)], (0, .050, 0), Y, Z, 28, 'trim'), lathe([(.014, .054), (.019, .056), (.019, .074), (.012, .076)], mat='trim', n=14)]
    a = np.linspace(-grip, .045, 30); out.append(lathe(np.stack([.0155 + .0018 * np.cos(np.arange(30) * math.pi), a], 1), n=14, mat='lace', smooth=80)); out.append(lathe([(.001, -grip - .012), (.017, -grip - .008), (.019, -grip + .010), (.015, -grip + .016)], mat='trim', n=14)); return out


def yari():
    out = [tube([(0, y, 0) for y in np.linspace(-.74, .98, 8)], .0135, 'lacquer', None, 10, up=Z), lathe([(.014, .84), (.020, .85), (.020, .97), (.014, .99)], mat='trim', n=14), blade(.32, .046, .14, .018, .99, 2.0), lathe([(.001, -.80), (.016, -.75), (.016, -.70), (.012, -.69)], mat='trim', n=12)]
    out.append(lathe([(.016, .85), (.040, .79), (.036, .70), (.014, .66)], mat='accent', n=16)); out += [lathe([(.0145, y), (.0165, y + .003), (.0165, y + .012), (.0145, y + .015)], mat='trim', n=12) for y in (.10, .30, .50)]; return out


def kanabo(long=.98):
    """An iron club with studs."""
    prof = [(.001, -.30), (.020, -.29), (.024, -.27), (.016, -.25), (.0155, .10), (.022, .12), (.022, .15), (.024, .20), (.040, .62), (.046, long - .03), (.040, long - .005), (.001, long)]
    out = [lathe(prof, mat='dark', n=8, smooth=20), lathe([(.018, -.12), (.021, -.115), (.021, .095), (.018, .10)], mat='lace', n=14)]
    for y in np.linspace(.27, long - .07, 9):
        r = float(np.interp(y, [.20, .62, long - .03], [.024, .040, .046]))
        for k in range(8):
            if (int(round((y - .27) / .08)) + k) % 2: continue
            a = (k + .5) / 8 * 2 * math.pi; d = V(math.sin(a), 0, math.cos(a)); out.append(lathe([(.001, .017), (.005, .012), (.010, .002), (.011, -.004)], d * r * .93 + Y * y, d, Y, 8, 'trim'))
    out += [lathe([(r - .002, y - .010), (r + .004, y - .008), (r + .004, y + .008), (r - .002, y + .010)], mat='trim', n=8, smooth=20) for y, r in ((.205, .026), (long - .035, .048))]; return out


def shakujo():
    """The staff of a monk with its rings."""
    out = [tube([(0, y, 0) for y in np.linspace(-1.02, .56, 9)], .0135, 'wood', None, 10, up=Z), lathe([(.014, .50), (.024, .52), (.017, .55), (.028, .58), (.014, .60)], mat='trim', n=16), lathe([(.001, -1.06), (.016, -1.03), (.012, -.98)], mat='trim', n=12), lathe([(.014, -.10), (.020, -.095), (.020, .095), (.014, .10)], mat='lace', n=14)]
    a = np.linspace(-.5 * math.pi, 1.5 * math.pi, 40); big = np.stack([.088 * np.cos(a) * (1 + .10 * np.sin(a)), .695 + .100 * np.sin(a), 0 * a], 1); out.append(tube(big, .0095, 'trim', None, 10, up=Z, caps=False))
    for k in (-1, 1):
        for j, h in enumerate((.655, .72)):
            c = V(k * .095, h - .022, 0); b = np.linspace(0, 2 * math.pi, 20); out.append(tube(np.stack([c[0] + k * .010 + 0 * b, c[1] + .026 * np.sin(b), .026 * np.cos(b)], 1), .0042, 'trim', None, 6, caps=False))
    out.append(lathe([(.014, .79), (.018, .805), (.010, .825), (.014, .835), (.001, .880)], mat='trim', n=14)); out.append(crystal((0, .695, 0), .034, .055)); return out


def lotus(long=.62):
    """The staff of the queen: a flower around the stone."""
    out = [tube([(0, y, 0) for y in np.linspace(-.42, long, 8)], .0115, 'lacquer', None, 12, up=Z), lathe([(.012, -.09), (.0175, -.085), (.0175, .085), (.012, .09)], mat='lace', n=14), lathe([(.001, -.47), (.018, -.45), (.020, -.43), (.011, -.41)], mat='trim', n=14), lathe([(.012, long - .07), (.024, long - .05), (.015, long - .02), (.032, long + .010), (.012, long + .026)], mat='trim', n=18), crystal((0, long + .125, 0), .036, .080)]
    for row, (count, lean, size) in enumerate(((8, .95, .085), (8, .55, .105))):
        for i in range(count):
            a = (i + row * .5) / count * 2 * math.pi; d, s = V(math.cos(a), 0, math.sin(a)), V(-math.sin(a), 0, math.cos(a)); t = np.linspace(0, 1, 8); g = []
            for q in t: half = .026 * math.sin(min(q * 1.12 + .08, 1) * math.pi) ** .7; mid = d * (.016 + size * (lean * q - .25 * lean * q * q)) + Y * (long + .012 + size * (1.35 - lean * .7) * q ** 1.1); g.append([mid - s * half + d * .006, mid, mid + s * half + d * .006])
            p = sheet(g, 'accent' if row == 0 else 'trim', None, False, V(0, long + .15, 0), smooth=70); out.append(p); q_ = sheet(np.array(g) + d * -.002, 'trim', None, False, V(0, long + .15, 0), smooth=70).flip(); out.append(q_)
    return out


# ------------------------------------------------ the figures

def armour(f, belly=0.0, big=1.0, rows_=5, legs=True):
    out = breast(f, belly=belly) + skirts(f, rows_=rows_) + both(kote(f) + hakama(f) + suneate(f) + shoes(f) + sode(f, .27 * big, .25 * big)); return out


def long_sleeves(f, mat='accent', edge='trim', long=.24, end=-.03, start=.01):
    """Sleeves that hang down like a bag, open at the hand."""
    L = f.at['hand.l'][0] - f.at['upperarm.l'][0]; a = f.arm.a[0] - f.at['upperarm.l'][0]
    w = lambda v: (lambda x: {'shoulder.l': 1 - step(.0, .06, x), 'upperarm.l': step(0, .06, x) * (1 - step(L / 2 - .05, L / 2 + .05, x)), 'lowerarm.l': step(L / 2 - .05, L / 2 + .05, x)})(v[:, 0] - f.at['upperarm.l'][0])
    return [plate(f.arm, start - a, L - a + end, lambda s, u, t: .018 + .022 * step(.1, .7, s) + long * step(.12, .80, s) * bump(np.abs(u), math.pi, .62) + .004 * np.cos(u * 6) * step(.1, .5, s), w, n=20, m=60, mat=mat, edge=edge, tw=.024, bead=.004, lip=.02, ends=(False, True), smooth=60)]


def pawn():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b, 'cloth'); cape_ = []
    out += breast(f) + skirts(f, rows_=3, y1=.86, flare=.06) + both(kote(f) + hakama(f) + suneate(f) + shoes(f)) + obi(f) + jingasa() + held(f, 'r', yari())
    out += [plate(f.neck, -.02, .055, lambda s, u, t: .012 + .030 * (1 - s), {'neck': .5, 'chest': .5}, n=6, m=36, mat='accent', edge='accent', tw=.010, bead=.004)]; return b, out


def knight():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b, 'cloth') + armour(f) + obi(f, y=1.045) + scabbard(f) + kabuto() + mempo(f)
    h = horsehead(.27, (0, 1.838, .008), mat='lacquer', hair='accent', low=.16); h.group = 'Head'; h.w = {'head': 1}; out.append(h)
    out += cape(width=.42, bottom=.36, flare=.78, folds=5, clasp=False) + held(f, 'r', katana()); return b, out


def eboshi(y=1.735):
    """The tall hat of a priest. It has the shape and the cut of the bishop."""
    out = mitre(y)[:1]; out[0].mat = np.array(['felt'] * len(out[0].f)); w = {'head': 1}
    out.append(lathe([(.112, -.018), (.121, -.012), (.123, .006), (.121, .022), (.112, .028)], (0, y, 0), mat='lace', w=w, group='Head', n=40, squash=.93)); out.append(ball((0, y + .366, 0), .020, 'trim', w, 16, 'Head')); out.append(lathe([(.001, .004), (.022, .004), (.026, .0)], (0, y + .085, .124), (0, .05, 1), Y, 24, 'trim', w, group='Head'))
    for k in (-1, 1): out += [tube([(k * .106, y - .01, .015), (k * .094, 1.63, .045), (k * .040, 1.578, .095), (0, 1.566, .108)], .0055, 'lace', w, 6, 'Head'), tube([(k * .004, 1.566, .110), (k * .022, 1.50, .135), (k * .030, 1.42, .165)], .0055, 'lace', {'head': .3, 'chest': .7}, 6, 'Head')]
    return out


def beads(f, n=26, r=.0165):
    """A string of large beads."""
    out = []; w = {'chest': 1}
    for i in range(n):
        a = i / n * 2 * math.pi; front = .5 + .5 * math.cos(a); y = 1.485 - .235 * front ** 2.2; x = .150 * math.sin(a) * (1 - .15 * front); u = math.asin(max(-1, min(1, x / .19))); z = (float(f.torso.a[2] + f.torso.thick(max(y - .98, .1), u) * math.cos(u)) + .050) if math.cos(a) > 0 else -.02 + .135 * math.cos(a)
        if math.cos(a) > 0: z = z * min(1, math.cos(a) * 2.2) + (1 - min(1, math.cos(a) * 2.2)) * .02
        out.append(ball((x, y, z), r * (1.45 if i == 0 else 1), 'trim' if i % 13 == 0 else 'wood', w, 12))
    return out


def bishop():
    b = body(r=1, l=.35); f = fit(b); out = face(b, low=1.40) + bare(b, lambda n, c: np.char.startswith(n, 'hand') | (np.char.startswith(n, 'lowerarm') & (np.abs(c[:, 0]) > .62)), 'skin:Male', name='SuperHero') + hair('Hair_Beard', 'whitehair', size=1.05)
    out += [plate(f.torso, .06, .50, lambda s, u, t: .020 + .010 * bump(u, 0, .8), trunk, n=14, m=52, mat='cloth', edge='cloth', tw=.01)] + robe(f, low=.03, wide=.36, folds=9, depth=.014, edge='accent')
    out += both(long_sleeves(f, 'cloth', 'accent', .20, .0, -.10)) + mantle(f, mat='accent', y0=1.52, y1=1.16, wide=.33, front=.215, folds=.003, off=.012) + [plate(f.neck, -.045, .060, lambda s, u, t: .009 + .050 * (1 - s) ** 1.6, {'neck': .5, 'chest': .5}, n=9, m=36, mat='cloth', edge='accent', tw=.012, ends=(False, True))]
    out += eboshi() + obi(f, y=1.07, h=.075, mat='accent') + beads(f) + held(f, 'r', shakujo()); return b, out


def tenshu(y=1.50, r=.118, w={'head': 1}, group='Head'):
    """A helmet like the tower of a Japanese castle: walls, windows and three curved roofs."""
    c = V(0, y, .004); out = []
    def box(y0, y1, a0, a1, mat, m=4, bend=0.0, n=5):
        """A tower with four walls and slightly round corners."""
        an = np.arange(48) / 48 * 2 * math.pi - math.pi; sq = 1 / np.maximum(np.abs(np.cos(an)), np.abs(np.sin(an))); sq = np.minimum(sq, 1.33); q = np.linspace(0, 1, n); g = np.array([[(((a0 + (a1 - a0) * (t + bend * t * (1 - t))) * s_ * math.sin(a)), y0 + (y1 - y0) * t, (a0 + (a1 - a0) * (t + bend * t * (1 - t))) * s_ * math.cos(a)) for a, s_ in zip(an, sq)] for t in q]) + c
        return sheet(g, mat, w, True, lambda p: p * V(0, 1, 0), group, 30)
    def roof(y0, high, a0, a1, over=.035, lift=.016):
        """Curved, with raised corners, and golden along the edge."""
        an = np.arange(64) / 64 * 2 * math.pi - math.pi; sq = 1 / np.maximum(np.abs(np.cos(an)), np.abs(np.sin(an))); corner = np.clip((sq - 1) / .414, 0, 1) ** 2; t = np.linspace(0, 1, 9); ra = (a1 + over) + (a0 - a1 - over) * t; hh = high * t ** 1.7; ridge = .0022 * np.abs(np.sin(an * 24))
        ring = lambda rr, hy, k: np.stack([rr * sq * np.sin(an), y0 + hy + corner * lift * k, rr * sq * np.cos(an)], 1) + c
        g = np.stack([ring(ra[i] + ridge * (i < 8) * .8, hh[i] + ridge, (1 - t[i]) ** 2) for i in range(9)]); under = np.stack([ring(a0 * .98, -.004, 0), ring(a1 + over - .004, -.010, 1), ring(a1 + over + .003, -.006, 1), ring(a1 + over + .003, .003, 1), ring(a1 + over, .004, 1)])
        return [sheet(g, 'dark', w, True, lambda p: p * V(0, 1, 0) - Y * .05, group, 45), sheet(under, np.array(['wood', 'trim', 'trim', 'trim'], object)[:, None].repeat(64, 1), w, True, lambda p: p * V(0, 1, 0) + Y * .012, group, 40)]
    out.append(box(0, .070, r * 1.12, r * .95, 'stone', bend=-.4)); out.append(box(.070, .172, r * .90, r * .88, 'cloth')); out += roof(.165, .050, r * .62, r * .92, .040)
    out.append(box(.200, .262, r * .66, r * .64, 'cloth')); out += roof(.256, .042, r * .40, r * .66, .034); out.append(box(.285, .330, r * .42, r * .41, 'cloth')); out += roof(.326, .062, r * .03, r * .43, .030, .014)
    # Two golden fish on the roof ridge.
    out.append(tube([c + V(x, .384, 0) for x in (-.034, .034)], .006, 'trim', w, 8, group, up=Z))
    for k in (-1, 1): out.append(tube([c + V(k * (.030 + .008 * math.sin(t * 2.5)), .386 + .040 * t, 0) for t in np.linspace(0, 1, 7)], [.007, .009, .009, .008, .006, .007, .002], 'trim', w, 8, group, up=Z, flat=.6))
    # The slits for the eyes, and windows.
    def pane(x, y0, half, high_, z, mat='void', turn_=0):
        q = V(x, y0, z); g = np.array([[(x + d * half, y0 + e * high_, z) for d in (-1, 1)] for e in (-1, 1)], float) @ turn(Y, turn_).T + c; return sheet(g, mat, w, False, c + V(0, y0, 0), group)
    for k in (-1, 1): out += [pane(k * .046, .124, .036, .0135, r * .905, 'trim'), pane(k * .046, .124, .031, .0085, r * .915)]
    for a in (math.pi / 2, math.pi, -math.pi / 2): out += [pane(x, .120, .010, .022, r * .905, turn_=a) for x in (-.055, -.018, .018, .055)]
    for a in (0, math.pi / 2, math.pi, -math.pi / 2): out += [pane(x, .231, .008, .016, r * .668, turn_=a) for x in (-.040, 0, .040)] + [pane(0, .308, .010, .011, r * .425, turn_=a)]
    # Beams along the walls.
    for a in (0, math.pi / 2, math.pi, -math.pi / 2): out += [pane(0, .084, r * .90, .006, r * .906, 'wood', a), pane(0, .160, r * .90, .005, r * .899, 'wood', a), pane(0, .212, r * .66, .004, r * .668, 'wood', a)]
    return out


def rook():
    b = body(); f = fit(b); out = gloves(b, 'cloth') + breast(f, off=.026, belly=.030) + skirts(f, rows_=6, y1=.70, flare=.12, off=.034) + both(kote(f) + hakama(f, wide=.070) + suneate(f) + shoes(f) + sode(f, .35, .30, 7, up=.098)) + obi(f, y=1.05, h=.075)
    out += [plate(f.neck, -.05, .070, lambda s, u, t: .016 + .055 * (1 - s) ** 1.5, {'neck': .4, 'chest': .6}, n=8, m=44, mat='lace', edge='lacquer', tw=.010)] + tenshu() + cape(width=.44, bottom=.42, flare=.80, clasp=False) + held(f, 'r', kanabo()); return b, out


def kimono(f, folds=8):
    """A long gown that closes in front, a broad sash with a bow at the back."""
    out = robe(f, low=.022, wide=.315, folds=folds, mat='accent', edge='trim', waist=1.05, off=.026, depth=.012, tail=.45); P = out[0].surface
    out += [plate(f.torso, .05, lambda u: .455 - .15 * bump(u, 0, .34), lambda s, u, t: .020 + .003 * np.cos(u * 9), trunk, n=14, m=56, mat='accent', edge='cloth', tw=.020, bead=.004)]
    out += [plate(f.torso, .075, .235, lambda s, u, t: .034 + .003 * np.cos(s * 6), trunk, n=8, m=52, mat='cloth', edge='trim', tw=.012, bead=.003), plate(f.torso, .147, .163, lambda s, u, t: .042, trunk, n=2, m=52, mat='lace', edge='lace', tw=.005)]; z = float(f.torso.a[2] + f.torso.thick(.155, 0.0)) + .046; out.append(ball((0, 1.135, z), .015, 'pearl', trunk, 12))
    zb = float(f.torso.a[2] - f.torso.thick(.155, math.pi)) - .040
    for k in (-1, 1):
        t = np.linspace(0, 1, 9); out.append(sheet([[(k * (.010 + .155 * math.sin(q * 1.5)), 1.150 + .060 * q + d * (.030 + .055 * q), zb - .020 - .055 * math.sin(q * 3.0)) for d in (-1, -.5, 0, .5, 1)] for q in t], 'cloth', {'spine.2': 1}, False, V(0, 1.15, 0), smooth=70)); out.append(sheet([[(k * (.020 + .050 * q) + d * .034, 1.11 - .42 * q, zb - .020 - .035 * q) for d in (-1, 0, 1)] for q in t], np.array([['trim' if i == 7 else 'cloth'] * 2 for i in range(8)], object), lambda v: {'spine.2': step(.85, 1.1, v[:, 1]), 'hips': 1 - step(.85, 1.1, v[:, 1])}, False, V(0, 1, 0), smooth=70))
    out.append(ball((0, 1.15, zb - .022), .030, 'cloth', {'spine.2': 1}, 14, stretch=(.8, 1.2, .8))); return out


def pins(y=1.80):
    """Golden pins in the hair, like the points of a crown."""
    out = []; w = {'head': 1}
    for k in (-1, 1):
        for i, a in enumerate((.55, .85, 1.15)):
            d = V(k * math.sin(a), math.cos(a), -.15); p = V(0, y, -.045); out += [tube([p + d * .06, p + d * .185], .0042, 'trim', w, 6, 'Crown'), ball(p + d * .192, .0115, 'pearl' if i % 2 else 'trim', w, 10, 'Crown')]
    return out


def queen():
    b = body('base/Superhero_Female_FullBody.gltf', l=.35); f = fit(b, True); out = face(b, 'skin:Female', 1.44) + bare(b, lambda n, c: np.char.startswith(n, 'hand') | (np.char.startswith(n, 'lowerarm') & (np.abs(c[:, 0]) > .60)), 'skin:Female', name='Superhero') + hair('Hair_Long', 'hair:2') + bare(b, lambda n, c: np.isin(n, ['neck', 'chest', 'shoulder.l', 'shoulder.r']) & (c[:, 1] > 1.36) & (c[:, 1] < 1.46), 'skin:Female', name='Superhero')
    out += kimono(f) + both(long_sleeves(f)) + [plate(f.neck, -.035, .020, lambda s, u, t: .012 + .030 * (1 - s), {'neck': .3, 'chest': .7}, 28, 332, n=6, m=40, mat='cloth', edge='trim', tw=.010)]
    out += circlet(1.728, .092, .140, 9) + pins() + both(shoes(f) + [plate(f.shin, .16, f.shin.long - .01, lambda s, u, t: .008, {'lowerleg.l': 1}, n=6, m=24, mat='cloth', edge='cloth', tw=.01)]) + held(f, 'r', lotus()); return b, out


def king():
    b = body(); f = fit(b); out = face(b, low=1.45) + gloves(b, 'cloth') + breast(f, off=.020) + skirts(f, rows_=6, y1=.72, flare=.13, off=.032) + both(kote(f) + hakama(f, wide=.050) + suneate(f) + shoes(f) + sode(f, .32, .28, 6, up=.090)) + obi(f, y=1.045, h=.06) + scabbard(f, .78)
    out += kabuto(high=.170, neck=6, flare=.130, low=1.53) + mempo(f) + horns(); top = V(0, 1.905, .122); w = {'head': 1}
    out += [ball(V(0, 1.795, .134), .026, 'trim', w, 16, 'Crown', stretch=(1, 1, .5)), ball(V(0, 1.795, .144), .012, 'pearl', w, 12, 'Crown'), tube([V(0, 1.80, .130), top + Y * .100], .0110, 'trim', w, 8, 'Crown', up=Z), tube([top + Y * .050 + X * k for k in (-.044, .044)], .0110, 'trim', w, 8, 'Crown', up=Z)]
    out += cape(width=.46, bottom=.05, flare=1.10, sweep=.34) + held(f, 'r', katana(1.08, .042, .075, .22, .050)); return b, out
