# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The six figures. Each wears its own chess piece."""
from forge import *

TORSO = ('hips', 'spine', 'spine.2', 'chest', 'neck', 'shoulder.l', 'shoulder.r')
BODIES = {}


def body(file='base/Superhero_Male_FullBody.gltf', l=1.0, r=1.0):
    key = (file, l, r)
    if key not in BODIES: BODIES[key] = Body(file, {'l': l, 'r': r})
    return BODIES[key]


def trunk(v, slack=0.0):
    """How the bones of the back share something that is worn around the body."""
    y = v[:, 1]; a, b, c = step(1.00, 1.10, y), step(1.10, 1.22, y), step(1.20, 1.33, y)
    return {'hips': 1 - a, 'spine': a * (1 - b), 'spine.2': a * b * (1 - c), 'chest': a * b * c}


def skirt(v):
    """Cloth around the legs goes with both of them."""
    y, x = v[:, 1], v[:, 0]; leg = step(1.0, .74, y) * .58; k = step(-.12, .12, x)
    return {'hips': 1 - leg, 'upperleg.l': leg * k, 'upperleg.r': leg * (1 - k)}


def drape(v):
    """A cape hangs on three hinges, one below the other."""
    a, b = step(1.17, .93, v[:, 1]), step(.75, .51, v[:, 1])
    return {'wind.1': 1 - a, 'wind.2': a * (1 - b), 'wind.3': a * b}


class Fit:
    """The measures of a body, ready for armour."""
    def __init__(s, b, female=False):
        s.b, s.at = b, b.at; at = b.at; s.female = female
        zt = lambda y: np.interp(y, [.9, 1.05, 1.25, 1.45, 1.6], [-.015, .0, .0, -.02, -.02])
        side = .172 if female else .20
        s.torso = Limb(b.region(*TORSO), (0, .98, -.008), (0, 1.52, -.018), Z, reach=(-.02, .02), inside=lambda o, d: (side if o[1] > 1.36 else .30) / max(abs(d[0]), .02), soft=2.5)
        s.hips = Limb(b.region('hips', 'upperleg.l', 'upperleg.r', 'spine'), (0, 1.10, -.015), (0, .62, -.03), Z, reach=(-.02, .02), soft=3)
        s.neck = Limb(b.region('neck', 'head', 'shoulder.l', 'shoulder.r', 'chest'), (0, 1.46, -.03), (0, 1.60, -.01), Z, reach=(0, 0), limit=.16)
        s.head = Limb(b.region('head', 'neck'), (0, 1.50, .005), (0, 1.80, .005), Z, reach=(0, .02), soft=3)
        s.upper = Limb(b.region('shoulder.l', 'upperarm.l', 'lowerarm.l'), at['upperarm.l'], at['lowerarm.l'], Y, reach=(0, .08), limit=.16)
        s.arm = Limb(b.region('upperarm.l', 'lowerarm.l', 'hand.l'), at['upperarm.l'] + X * .05, at['hand.l'], Y, reach=(0, .12), limit=.14)
        s.lower = Limb(b.region('upperarm.l', 'lowerarm.l', 'hand.l'), at['lowerarm.l'], at['hand.l'], Y, reach=(-.06, .10), limit=.14)
        s.thigh = Limb(b.region('hips', 'upperleg.l', 'lowerleg.l'), at['upperleg.l'], at['lowerleg.l'], Z, reach=(-.02, .10), limit=.17)
        s.shin = Limb(b.region('upperleg.l', 'lowerleg.l', 'foot.l'), at['lowerleg.l'], at['foot.l'] + V(0, 0, .01), Z, reach=(-.10, .03), limit=.15)
        f = at['foot.l']; s.foot = Limb(b.region('foot.l', 'toes.l'), (f[0], .045, -.135), (f[0] + .012, .028, .165), Y, reach=(0, .02), limit=.11, soft=2)


FITS = {}
def fit(b, female=False):
    if id(b) not in FITS: FITS[id(b)] = Fit(b, female)
    return FITS[id(b)]


def both(parts): return parts + [p.mirror() for p in parts]


def named(group, parts):
    for p in parts: p.group = group
    return parts


# ------------------------------------------------ pieces of armour

def cuirass(f, off=.012, flutes=0, keel=.016, low=1.06, high=1.475, mat='steel', edge='trim', belly=.012, w=trunk):
    t0, top = low - .98, high - .98
    ridge = lambda s, u, t: keel * bump(u, 0, .22) * step(0, .35, s) * step(1, .7, s) + belly * bump(u, 0, .9) * bump(s, .32, .32)
    fl = (lambda s, u, t: .0035 * np.cos(u * flutes) * step(.05, .3, s) * step(.95, .6, s) * step(.15, .5, np.abs(u))) if flutes else (lambda s, u, t: 0)
    neck = lambda u: top - .035 * bump(np.abs(u), 0, .45) + .012 * bump(np.abs(u), 1.5, .5)
    return [plate(f.torso, lambda u: t0 + .012 * bump(u, 0, .5) * -1, neck, lambda s, u, t: off + ridge(s, u, t) + fl(s, u, t), w, n=20, m=56, mat=mat, edge=edge, tw=.011)]


def gorget(f, h=.075, flare=.02, mat='steel', edge='trim', w={'neck': .5, 'chest': .5}, y=1.465):
    a = y - 1.46
    r = lambda s, u, t: .010 + flare * (1 - s) ** 2 * 1.6 + .006 * step(.8, 1, s)
    return [plate(f.neck, a, a + h, r, w, n=8, m=36, mat=mat, edge=edge, tw=.008),
            plate(f.neck, a - .02, a + .018, lambda s, u, t: .030 + .030 * (1 - s), {'chest': 1}, n=4, m=36, mat=mat, edge=edge, tw=.008)]


def pauldron(f, size=1.0, bands=3, mat='steel', edge='trim', spike=0.0, w=None, ribs=0):
    """A dome over the shoulder and plates below it. In the T-pose it sits on top; with the arm down it looks outwards."""
    at = f.at['upperarm.l']; w = w or {'upperarm.l': .62, 'shoulder.l': .38}; out = []
    n, m = 14, 40; R = .118 * size; c = at + V(.012, -.028, .004); a = np.arange(m) / m * 2 * math.pi
    long = 78 + 16 * np.abs(np.sin(a)) - 26 * np.clip(-np.cos(a), 0, 1) + 16 * np.clip(np.cos(a), 0, 1)
    s, h, e = rows(n, R * 1.4, .010, (False, True)); S, A = np.meshgrid(s, a, indexing='ij'); th = S * (long[None] * RAD)
    r = R * (1 + .05 * np.sin(th) ** 2 + .035 * step(.5, 1, S)) + h[:, None] * .003 + spike * bump(th, 0, .22) + ribs * .0022 * np.cos(A * 12) * step(.2, .5, S) * step(.98, .8, S)
    d = np.stack([np.cos(A) * np.sin(th) * 1.05, np.cos(th), np.sin(A) * np.sin(th) * 1.02], -1)
    P = c + r[..., None] * d; lip = c + (r[-1:, :, None] - .012) * d[-1:]
    out.append(sheet(np.concatenate([P, lip]), np.concatenate([np.where((e[:-1] & e[1:])[:, None], edge, mat).astype(object) * np.ones((1, m), int), np.full((1, m), edge, object)]), w, True, c))
    out.append(lathe([(.001, .012), (.009, .010), (.015, .004), (.017, -.004)], c + Y * R, Y, Z, 14, edge, w))
    for i in range(bands):
        k = .5 + .5 * (i + 1) / bands
        out.append(plate(f.upper, .062 + i * .036, .062 + i * .036 + .052, (lambda i: lambda s, u, t: (.040 - i * .007) * size + .007 * s)(i), {'upperarm.l': k * .4 + .6, 'shoulder.l': .4 - k * .4}, -118, 118, mat=mat, edge=edge, n=4, m=22, tw=.007, bead=.002))
    return out


def armour_arm(f, mat='steel', edge='trim', cuff=.030, spike=.0, upper=True):
    out = []; off = f.at['lowerarm.l'][0] - f.arm.a[0]
    if upper: out.append(plate(f.arm, off - .115, off - .035, lambda s, u, t: .008 + .003 * s, {'upperarm.l': 1}, n=6, m=26, mat=mat, edge=edge, tw=.007, bead=.002))
    # The elbow: a cup at the back with a wing on the outer side.
    out.append(plate(f.arm, off - .046, off + .046, lambda s, u, t: .011 + (.020 + spike) * bump(u, -math.pi / 2, .75) * bump(s, .5, .30) + .010 * bump(s, .5, .2), {'upperarm.l': .5, 'lowerarm.l': .5}, n=9, m=34, mat=mat, edge=edge, tw=.006, bead=.002))
    end = f.lower.long
    out.append(plate(f.lower, .035, end - .035, lambda s, u, t: .008 + .005 * bump(u, 0, .35), {'lowerarm.l': 1}, n=10, m=28, mat=mat, edge=edge, tw=.007, bead=.002))
    out.append(plate(f.lower, end - .075, end + .012, lambda s, u, t: .012 + cuff * (1 - s) ** 1.6, {'lowerarm.l': .55, 'hand.l': .45}, n=8, m=28, mat=mat, edge=edge, tw=.007, bead=.002))
    for i in range(3):
        out.append(plate(f.lower, end + .010 + i * .026, end + .044 + i * .026, lambda s, u, t: .007 + .003 * s, {'hand.l': 1}, -78, 78, n=3, m=14, mat=mat, edge=mat, tw=.005, bead=.0015, lip=.006))
    return out


def armour_leg(f, mat='steel', edge='trim', wing=.022, ridge=.010, spike=0.0):
    out = []; L = f.thigh.long
    out.append(plate(f.thigh, .10, L - .055, lambda s, u, t: .010 + .006 * bump(u, 0, .4), {'upperleg.l': 1}, -132, 132, n=12, m=32, mat=mat, edge=edge, tw=.009))
    k = {'upperleg.l': .45, 'lowerleg.l': .55}
    out.append(plate(f.thigh, L - .085, L - .030, lambda s, u, t: .014 + .006 * s, {'upperleg.l': .8, 'lowerleg.l': .2}, -112, 112, n=4, m=26, mat=mat, edge=edge, tw=.006, bead=.002))
    out.append(plate(f.thigh, L - .050, L + .050, lambda s, u, t: .014 + (.030 + spike) * bump(u, 0, .42) * bump(s, .5, .3) + .012 * bump(s, .5, .25) + wing * bump(u, 1.45, .45) * bump(s, .5, .33), k, -128, 128, n=10, m=36, mat=mat, edge=edge, tw=.007))
    out.append(plate(f.shin, .030, .085, lambda s, u, t: .016 - .004 * s, {'lowerleg.l': .8, 'upperleg.l': .2}, -112, 112, n=4, m=26, mat=mat, edge=edge, tw=.006, bead=.002))
    out.append(plate(f.shin, .070, f.shin.long - .010, lambda s, u, t: .009 + ridge * bump(u, 0, .28) * step(0, .2, s) + .010 * step(.86, 1, s), {'lowerleg.l': 1}, n=16, m=34, mat=mat, edge=edge, tw=.008))
    return out


def sabaton(f, mat='steel', edge='trim', long=.0):
    flat = lambda p: np.stack([p[..., 0], np.maximum(p[..., 1], .004), p[..., 2]], -1); out = []; w = lambda v: {'foot.l': step(.085, .035, v[:, 2]), 'toes.l': step(.035, .085, v[:, 2])}
    cuts = [0, .10, .145, .185, .225, .262, .318 + long]
    for i, (a, b) in enumerate(zip(cuts, cuts[1:])):
        last = i == len(cuts) - 2; b2 = b if last else b + .012
        shape = (lambda s, u, t: .010 + .006 * s - .034 * np.maximum(s - .35, 0) ** 1.7) if last else (lambda s, u, t: .010 + .005 * s)
        out.append(plate(f.foot, a, b2, shape, w, -150, 150, n=8 if last else 4, m=26, mat=mat, edge=edge if last or i == 0 else mat, tw=.006, bead=.0016, lip=.060 if last else .010, pull=flat))
    return out


def faulds(f, count=4, y0=1.075, y1=.86, flare=.045, mat='steel', edge='trim', w=None):
    w = w or (lambda v: {'hips': np.ones(len(v))})
    long = (y0 - y1) / count
    return [plate(f.hips, 1.10 - y0 + i * long, 1.10 - y0 + (i + 1.28) * long, (lambda i: lambda s, u, t: .016 + flare * ((i + s) / count) ** 1.3 + .004 * s)(i), w if i < 2 else skirt, n=4, m=52, mat=mat, edge=edge, tw=.007, bead=.0022) for i in range(count)]


def tassets(f, mat='steel', edge='trim', y=.90, long=.20):
    """The plates that hang over the thighs."""
    at = .971 - y
    point = lambda u: at + long + .05 * bump(u, .25, .5)
    return [plate(f.thigh, at, point, lambda s, u, t: .034 + .012 * s - .006 * np.abs(u - .25) + .008 * bump(u, .25, .2), {'upperleg.l': .72, 'hips': .28}, -52, 84, n=10, m=22, mat=mat, edge=edge, tw=.010, bead=.003)]


def belt(f, y=1.055, h=.042, mat='leather', buckle='trim', off=.024):
    t = 1.10 - y; r = float(f.hips.thick(t, 0.0)) + off
    out = [plate(f.hips, t - h / 2, t + h / 2, lambda s, u, t: off, {'hips': 1}, n=3, m=48, mat=mat, edge=mat, tw=.006, bead=.0015)]
    at = V(0, y, f.hips.a[2] + r + .004)
    out.append(lathe([(.001, .010), (.018, .010), (.030, .006), (.034, 0), (.030, -.004)], at, Z, Y, 24, buckle, {'hips': 1})); out.append(ball(at + Z * .010, .012, 'pearl', {'hips': 1}))
    return out


def cape(width=.46, bottom=.13, flare=.92, top=1.485, z=-.135, mat='accent', edge='trim', folds=7, depth=.030, round_=.10, sweep=.20, clasp=True, w=None, n=26, m=64):
    s, _, es = rows(n, 1.35, .028, (False, True)); u, _, eu = rows(m, width * 1.6, .028); S, U = np.meshgrid(s, u * 2 - 1, indexing='ij')
    half = .5 * (width + (flare - width) * S ** .9); y = top - (top - bottom) * S - .012 * (1 - S) * U ** 2
    fold = depth * (.25 + .95 * S) * np.cos(U * folds * math.pi * .98 + .5 * np.sin(3 * S)) * (1 - .35 * np.abs(U))
    x = U * half; back = z - sweep * S ** 1.35 + round_ * U ** 2 * (1 - .15 * S) * 1.1 + fold - .035 * bump(S, .10, .12) * 0
    P = np.stack([x, y, back], -1); cell = np.where((es[:-1] & es[1:])[:, None] | (eu[:-1] & eu[1:])[None], edge, mat).astype(object)
    c = sheet(P, cell, w or drape, False, V(0, 1.0, 5.0), 'Cape', 70); c.name = 'Cape'
    out = [c]
    if clasp:
        for x_ in (-1, 1): out.append(lathe([(.001, .014), (.020, .012), (.030, .004), (.030, -.004)], (x_ * .118, 1.462, .070), V(x_ * .3, .55, .8), Y, 20, 'trim', {'chest': 1}))
    return out


# ------------------------------------------------ weapons, in the own space of the hand: y is ahead, z is up

def slot(f, side):
    """The place of a closed hand and how it is turned."""
    k = 1 if side == 'l' else -1; at = f.at['hand.l'] + V(.083, -.030, .012); at[0] *= k
    return axes(f'handslot.{side}'), at


def held(f, side, parts, group='Body'):
    m, at = slot(f, side)
    for p in parts: p.moved(m, at); p.w = {f'handslot.{side}': 1}; p.group = group
    return parts


def blade(long=.92, wide=.052, tip=.16, thick=.010, start=.10, fuller=.62, waist=0.0, mat='blade'):
    y = np.r_[np.linspace(0, long - tip, 9), long - tip + tip * np.array([.3, .55, .75, .9, 1.0])]; k = np.where(y < long - tip, 1 - .22 * y / (long - tip), .78 * np.sqrt(np.maximum(1 - (y - long + tip) / tip, 0)) ** 1.25)
    half = wide / 2 * np.maximum(k, .01) * (1 - waist * bump(y, .10, .06)); f = np.where(y < fuller * long, 1, 0)
    prof = [(-1, 0), (-.72, .55), (-.30, 1), (0, .45), (.30, 1), (.72, .55), (1, 0), (.72, -.55), (.30, -1), (0, -.45), (-.30, -1), (-.72, -.55)]
    P = np.array([[(a * h, start + yy, b * thick / 2 * (1 if abs(a) > .01 else (1 if g else 2.0)) * max(kk, .05)) for a, b in prof] for yy, h, g, kk in zip(y, half, f, k)])
    p = sheet(P[:, :, [0, 1, 2]], mat, None, True, None, smooth=24); c = p.v[p.f].mean(1); n = np.cross(p.v[p.f[:, 1]] - p.v[p.f[:, 0]], p.v[p.f[:, 3]] - p.v[p.f[:, 0]])
    if (n * (c - c * V(0, 1, 0))).sum() < 0: p.flip()
    return p


def sword(long=.92, wide=.052, guard=.11, grip=.12, jewel=True, back=0.0):
    out = [blade(long, wide, start=.062)]
    out.append(tube([(-guard, .078, 0), (-guard * .7, .062, 0), (-.03, .054, 0), (.03, .054, 0), (guard * .7, .062, 0), (guard, .078, 0)], [.011, .009, .012, .012, .009, .011], 'trim', None, 12, up=Z))
    out += [ball((k * guard, .080, 0), .0145, 'trim') for k in (-1, 1)]
    a = np.linspace(-grip, .045, 22); out.append(lathe(np.stack([.0145 + .0016 * np.cos(np.arange(22) * math.pi), a], 1), n=16, mat='leather', smooth=80))
    out.append(ball((0, -grip - .014, 0), .024, 'trim', stretch=(1, 1, .7)))
    if jewel: out += [ball((0, -grip - .014, k * .014), .011, 'pearl') for k in (-1, 1)]; out += [ball((0, .056, k * .011), .010, 'pearl') for k in (-1, 1)]
    return out


def heater(emblem=None, wide=.46, high=.62, curve=.07, field='accent', off=.055):
    """A knight's shield. It looks along z, its top along y."""
    n, m = 26, 26; tw = .020
    s, hs, es = rows(n, high, tw); u, hu, eu = rows(m, wide, tw); S, U = np.meshgrid(s, u * 2 - 1, indexing='ij')
    half = wide / 2 * np.where(S < .38, 1.0, np.sqrt(np.clip(1 - (np.maximum(S - .38, 0) / .62) ** 1.9, 0, 1))) * (1 - .04 * bump(S, .15, .15)); half = np.maximum(half, .0015)
    y = high * .52 - high * S - .018 * (1 - U ** 2) * bump(S, 0, .12) * -1; x = U * half
    z = off + curve * (1 - (x / (wide / 2)) ** 2) + np.maximum(hs[:, None], hu[None]) * .006 + .012 * bump(S, .4, .5)
    P = np.stack([x, y, z], -1); cell = np.where((es[:-1] & es[1:])[:, None] | (eu[:-1] & eu[1:])[None], 'trim', field).astype(object)
    front = sheet(P, cell, None, False, V(0, 0, -5), smooth=45); back = P.copy(); back[..., 2] -= .012; rear = sheet(back, 'leather', None, False, V(0, 0, 5), smooth=45)
    out = [front, rear] + ([emblem] if emblem is not None else [])
    a = np.linspace(-2.6, 2.6, 24)
    return out


def horsehead(k, at, m=np.eye(3), mat='steel', hair='accent', cell=.0135, half=None, low=.12):
    """The horse looks along +z."""
    p = sculpt(lambda q: np.maximum(horse(q), low - q[..., 1]), (-.42, .08, -.27), (.36, 1.1, .27), cell, paint=lambda c: np.where(mane(c) < .012, hair, mat).astype(object))
    r = np.array([[0, 0, 1], [0, 1, 0], [-1, 0, 0]], float)  # -x becomes +z
    p.moved(r); p.moved(np.eye(3) * k); p.moved(m, at); return p


# ------------------------------------------------ the figures

def bare(b, keep, mat, group=None, name=None):
    """Those parts of a body that are not hidden by clothes. `keep` tells for every face whether it can be seen."""
    out = []
    for n, p in b.parts.items():
        if name and not n.startswith(name): continue
        w = p.weights(); names = np.array(list(w)); best = names[np.stack([w[x] for x in names]).argmax(0)]
        c = np.stack([p.v[p.f[:, i]] for i in range(3)]).mean(0); on = keep(best[p.f[:, 0]], c)
        if not on.any(): continue
        used, back = np.unique(p.f[on][:, :3], return_inverse=True); f = np.concatenate([back.reshape(-1, 3), np.full((on.sum(), 1), -1)], 1)
        m = mat(n) if callable(mat) else mat; q = Part(p.v[used], f, p.uv[on], m, {x: k[used] for x, k in w.items() if k[used].max() > 0}, group or 'Body', 75); q.raw = True; q.name = n; out.append(q)
    return out


def helm(top=1.862, wide=.103, front=.130, back=.124, beak=.066, low=1.515, mat='steel', slit=True, comb=.012, holes=True, w={'head': 1}):
    """A closed helmet with a pointed visor."""
    n, m = 30, 48; s = np.linspace(0, 1, n + 1); u = np.arange(m) / m * 2 * math.pi - math.pi; S, U = np.meshgrid(s, u, indexing='ij')
    mid = 1.70; yy = low + (top - low) * S
    up = np.clip((yy - mid) / (top - mid), 0, 1); dome = np.sqrt(np.maximum(1 - up ** 2.3, 0)); neck = 1 - .20 * step(mid - .03, low + .03, yy) + .16 * step(low + .045, low, yy)
    depth = np.where(np.cos(U) > 0, front, back); r = 1 / np.sqrt((np.cos(U) / depth) ** 2 + (np.sin(U) / wide) ** 2) * dome * neck
    r = r + beak * bump(U, 0, .42) * bump(yy, 1.655, .055) + .010 * bump(U, 0, .15) * step(1.86, 1.72, yy) + comb * (bump(U, 0, .07) + bump(np.abs(U), math.pi, .07)) * step(mid + .02, mid + .07, yy) * dome
    brow = 1.722 + .012 * np.cos(U); r = r + .007 * step(brow - .006, brow, yy) * step(brow + .035, brow + .02, yy) * (np.abs(U) < 1.9) * step(1.9, 1.6, np.abs(U))
    r = np.maximum(r, .0015); P = np.stack([r * np.sin(U), yy, r * np.cos(U) + .006], -1); c = V(0, 1.68, 0)
    out = [sheet(P, mat, w, True, lambda q: q * V(0, 1, 0), 'Head', 32)]
    ring = lambda y, t, k, mt='trim': plate_ring(P, yy, y, t, k, mt, w)
    out.append(ring(low + .006, .007, .004)); out.append(ring(1.722, .0055, .0065, 'trim'))
    if slit:
        for k in (-1, 1): out.append(over(P, yy, U, 1.688, .0095, k * .09, k * .95, .0035, 'void', w, tilt=.017))
    if holes:
        for i in range(-5, 6):
            if i: out.append(over(P, yy, U, 1.628 - abs(i) * .001, .018, i * .115 - .018, i * .115 + .018, .0028, 'void', w))
    return out


def surface(P, yy, y, u):
    """A point of a helmet and the way out of it."""
    n, m = P.shape[:2]; i = np.interp(y, yy[:, 0], np.arange(n)); j = (np.asarray(u) + math.pi) / (2 * math.pi) * m % m
    i0 = np.clip(i.astype(int), 0, n - 2); j0 = j.astype(int) % m; a, b = (i - i0)[..., None], (j - j.astype(int))[..., None]; j1 = (j0 + 1) % m
    p = (P[i0, j0] * (1 - b) + P[i0, j1] * b) * (1 - a) + (P[i0 + 1, j0] * (1 - b) + P[i0 + 1, j1] * b) * a
    out = np.cross(P[i0 + 1, j0] - P[i0, j0], P[i0, j1] - P[i0, j0]); out = unit(out); out *= np.sign((out * (p * V(1, 0, 1))).sum(-1, keepdims=True) + 1e-9); return p, out


def over(P, yy, U, y, half, u0, u1, up, mat, w, n=2, m=8, tilt=0.0):
    a, b = np.meshgrid(np.linspace(-1, 1, n + 1), np.linspace(u0, u1, m + 1), indexing='ij'); edge = np.sqrt(np.clip(1 - np.abs((b - (u0 + u1) / 2) / ((u1 - u0) / 2)) ** 6, 0, 1))
    p, o = surface(P, yy, y + tilt * (np.abs(b) - .3) + a * half * np.maximum(edge, .05), b); return sheet(p + o * up * .45, mat, w, False, lambda q: q * V(0, 1, 0), 'Head', 80)


def plate_ring(P, yy, y, half, up, mat, w, u0=-math.pi, u1=math.pi):
    a = np.linspace(-1, 1, 5); u = np.arange(48) / 48 * 2 * math.pi - math.pi; A, B = np.meshgrid(a, u, indexing='ij')
    p, o = surface(P, yy, y + A * half, B); return sheet(p + o * (up * np.sqrt(np.clip(1 - A ** 2, 0, 1)) + .0006)[..., None], mat, w, True, lambda q: q * V(0, 1, 0), 'Head', 80)


def plume(path, radius, mat='accent', w={'head': 1}, waves=22, group='Head', flat=.42):
    """Horsehair on a helmet: a bent brush with strands."""
    path = np.asarray(path, float); t = np.linspace(0, 1, 34); k = np.linspace(0, 1, len(path)); p = np.stack([np.interp(t, k, path[:, i]) for i in range(3)], 1)
    for _ in range(6): p[1:-1] = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4
    r = np.interp(t, np.linspace(0, 1, len(radius)), radius); r *= 1 + .10 * np.sin(t * 40); n = 40
    d = unit(np.gradient(p, axis=0)); top = np.cross(X, d); a = np.arange(n) / n * 2 * math.pi; rr = r[:, None] * (1 + .10 * np.sin(a * waves / 2 + t[:, None] * 7))
    P = p[:, None] + (rr * np.cos(a) * flat)[..., None] * X + (rr * np.sin(a))[..., None] * top[:, None]
    s = sheet(P, mat, w, True, None, group, 60); f = s.f; nn = np.cross(s.v[f[:, 1]] - s.v[f[:, 0]], s.v[f[:, 3]] - s.v[f[:, 0]]); near = p[np.repeat(np.arange(33), n)]
    return s if (nn * (s.v[f].mean(1) - near)).sum() > 0 else s.flip()


def relief(at, k, mat='trim', thick=.30, cell=.022):
    """The horse from the side, as on a coin. It looks to the left."""
    p = sculpt(lambda q: np.maximum(horse(q), .14 - q[..., 1]), (-.42, .08, -.27), (.36, 1.1, .27), cell, mat); p.v = p.v * V(k, k, k * thick) + np.asarray(at, float); return p


def under(b, cut=1.56):
    """Mail under the plates."""
    names = [f'{n}.{s}' for n in ('shoulder', 'upperarm', 'lowerarm', 'upperleg', 'lowerleg') for s in 'lr'] + ['neck', 'chest', 'hips']
    return bare(b, lambda n, c: np.isin(n, names) & (c[:, 1] < cut) & (c[:, 1] > .2) & ~((n == 'chest') & (c[:, 1] < 1.36)), 'mail', name='SuperHero')


def gloves(b, mat='leather', name='SuperHero'): return bare(b, lambda n, c: np.char.startswith(n, 'hand') & (np.abs(c[:, 0]) > .70), mat, name=name)


def face(b, kind='skin:Male', low=1.50):
    out = bare(b, lambda n, c: np.isin(n, ['head', 'neck']) & (c[:, 1] > low), lambda n: kind if n.startswith(('SuperHero', 'Superhero')) else 'eye' if n == 'Eyes' else 'hair:1' if kind.endswith('Male') and 'Fe' not in kind else 'hair:2', 'Head')
    return out


def hair(file, kind, move=(0, 0, 0), size=1.0):
    g = Body(f'base/{file}.gltf'); out = []
    for p in g.parts.values():
        c = V(0, 1.7, 0); p.v = (p.v - c) * size + c + np.asarray(move, float); p.mat[:] = kind; p.w = {'head': 1}; p.group = 'Head'; out.append(p)
    return out


def knight():
    b = body(); f = fit(b); out = under(b) + gloves(b)
    out += cuirass(f, flutes=22) + gorget(f) + faulds(f) + belt(f)
    out += both(pauldron(f, ribs=1) + armour_arm(f) + armour_leg(f) + sabaton(f) + tassets(f)) + helm()
    h = horsehead(.30, (0, 1.782, -.020), low=.17); h.group = 'Head'; h.w = {'head': 1}; out.append(h)
    out.append(plume([(0, 1.96, -.085), (0, 2.045, -.17), (0, 1.99, -.27), (0, 1.80, -.32), (0, 1.58, -.30)], [.014, .046, .064, .054, .008]))
    out += cape() + held(f, 'r', sword()) + held(f, 'l', heater(relief((.015, -.215, .150), .44, thick=.34)))
    return b, out


# ------------------------------------------------ pawn

def coif(f, w={'head': .6, 'neck': .4}, mat='mail', open_=58):
    out = [plate(f.head, .03, .30, lambda s, u, t: .012 + .004 * s, w, open_, 360 - open_, n=9, m=30, mat=mat, edge=mat, tw=.010, bead=.003, group='Head')]
    chest = lambda v: {'neck': step(1.44, 1.52, v[:, 1]), 'chest': 1 - step(1.44, 1.52, v[:, 1])}
    out.append(plate(f.neck, -.06, .085, lambda s, u, t: .012 + .075 * (1 - s) ** 1.4, chest, n=8, m=40, mat=mat, edge=mat, tw=.010, bead=.003)); return out


def kettle(y=1.752):
    """The iron hat of a foot soldier with the ball of the pawn."""
    c = (0, y, .008); w = {'head': 1}; k = dict(w=w, group='Head', n=40)
    out = [lathe([(.098, -.012), (.142, -.022), (.176, -.036), (.1805, -.034), (.177, -.028), (.144, -.008), (.108, .006), (.1085, .030), (.100, .066), (.078, .100), (.045, .124), (.022, .131)], c, mat='steel', smooth=30, **k)]
    out.append(lathe([(.176, -.038), (.1835, -.036), (.1835, -.030), (.177, -.026)], c, mat='trim', **k)); out.append(lathe([(.1085, .004), (.1135, .008), (.1135, .018), (.1085, .024)], c, mat='trim', **k))
    out.append(lathe([(.034, .124), (.040, .130), (.034, .138), (.020, .142), (.020, .152), (.030, .156), (.001, .160)], c, mat='trim', w=w, group='Head', n=24)); out.append(ball((0, y + .198, .008), .046, 'steel', w, 22, 'Head'))
    a = np.arange(12) / 12 * 2 * math.pi; out += [ball((.124 * math.sin(x), y - .002, .008 + .124 * math.cos(x)), .006, 'trim', w, 8, 'Head') for x in a]
    return out


def spear():
    out = [tube([(0, y, 0) for y in np.linspace(-.72, .98, 8)], .0135, 'wood', None, 10, up=Z)]
    out.append(lathe([(.014, .90), (.022, .92), (.017, .95), (.021, 1.02), (.012, 1.05)], mat='trim', n=14)); p = blade(.30, .070, .20, .016, 1.02, .8, waist=.0); out.append(p); out.append(lathe([(.001, -.80), (.016, -.73), (.017, -.70), (.012, -.68)], mat='steel', n=12))
    t = np.linspace(0, 1, 5); out.append(lathe([(.016, .84), (.034, .80), (.030, .70), (.014, .66)], mat='accent', n=16)); return out


def targe(r=.27, off=.055):
    c = (0, 0, off); out = [lathe([(r, -.012), (r + .008, .0), (r, .010), (r - .022, .013), (r - .026, .009)], c, Z, Y, 40, 'trim')]
    s = np.linspace(1, 0, 7); prof = [(max(k * (r - .02), .001), .008 + .050 * (1 - k * k)) for k in s]; a = np.arange(40) * 9 % 360; d = lathe(prof, c, Z, Y, 40, 'accent')
    q = d.v[d.f].mean(1); an = np.arctan2(q[:, 0], q[:, 1]); d.mat = np.where((np.floor(an / (math.pi / 4) + 8) % 2) > 0, 'accent', 'cloth').astype(object); out.append(d)
    out.append(lathe([(.075, .050), (.070, .062), (.062, .064), (.050, .080), (.030, .096), (.001, .104)], c, Z, Y, 28, 'steel')); out.append(lathe([(.001, -.004), (r, -.004)], c, Z, Y, 40, 'leather').flip())
    for x in np.arange(8) / 8 * 2 * math.pi: out.append(ball((math.sin(x) * (r - .011), math.cos(x) * (r - .011), off + .014), .008, 'steel', None, 8))
    return out


def pawn():
    b, h = body('outfits/Male_Ranger.gltf'), body(); f, fh = fit(b), fit(h); out = []
    for n, p in b.parts.items():
        if 'Hood' in n or 'Pauldron' in n: continue
        q = bare(b, lambda n_, c: np.ones(len(c), bool), (lambda n_: 'hand:Male') if 'Regular' in str(p.mat[0]) else 'dyed:Ranger/' + ('cloth' if 'Legs' in n else 'accent'), name=n)
        out += [x for x in q if x.name == n]
    out += face(h, low=1.545) + coif(fh) + kettle() + held(f, 'r', spear()) + held(f, 'l', targe())
    g = Part(np.zeros((0, 3)), np.zeros((0, 4)), np.zeros((0, 4, 2)), 'steel', {'hips': 1})
    out += both(armour_leg(f, wing=.012)[1:4]) + [p for p in both(pauldron(f, .92, bands=2)) ]
    return b, out


# ------------------------------------------------ bishop

def robe(f, low=.035, wide=.37, folds=13, mat='cloth', edge='trim', waist=1.06, gap=0.0, depth=.022, off=.022, n=22, m=84, tail=.0, group='Body', lift=0.0):
    """A gown from the waist to the floor. `gap` opens it in front, in degrees."""
    U0, U1 = gap * RAD, 2 * math.pi - gap * RAD; s, h, e = rows(n, waist - low, .040, (False, True)); u = np.linspace(U0, U1, m + (1 if gap else 0) + (0 if gap else 1))[: None if gap else -1]
    S, U = np.meshgrid(s, u, indexing='ij'); t = 1.10 - (waist - (waist - low) * S); top = f.hips.thick(np.minimum(t, .20), U) + off
    out_ = wide * (1 + tail * bump(np.abs(U - math.pi), 0, .8)) ; k = S ** .85; r = np.maximum(top * (1 - k) + out_ * k * .98, f.hips.thick(np.minimum(t, .46), U) + off) + depth * step(.04, .5, S) * (np.cos(U * folds) + .35 * np.cos(U * folds * 2.3 + 1)) + h[:, None] * .004
    y = waist - (waist - low) * S; P = np.stack([r * np.sin(U), y, f.hips.a[2] + r * np.cos(U) * .92], -1)
    cell = np.where((e[:-1] & e[1:])[:, None], edge, mat).astype(object) * np.ones((1, len(u) - (1 if gap else 0)), int)
    c = lambda q: q * V(0, 1, 0); out = [sheet(P, cell, skirt, not gap, c, group, 70)]
    out[0].surface = P; return out


def sleeves(f, mat='cloth', edge='trim', flare=.085, start=-.03, end=.03, puff=.0):
    L = f.at['hand.l'][0] - f.at['upperarm.l'][0]; w = lambda v: (lambda x: {'shoulder.l': 1 - step(.0, .06, x), 'upperarm.l': step(0, .06, x) * (1 - step(L / 2 - .05, L / 2 + .05, x)), 'lowerarm.l': step(L / 2 - .05, L / 2 + .05, x)})(v[:, 0] - f.at['upperarm.l'][0])
    a = f.arm.a[0] - f.at['upperarm.l'][0]
    return [plate(f.arm, start - a + .04, L - a + end, lambda s, u, t: .016 + puff * bump(s, .35, .2) + flare * step(.55, 1.0, s) * (1 + .55 * np.cos(u - math.pi)) + .006 * np.cos(u * 7) * step(.1, .5, s), w, n=20, m=44, mat=mat, edge=edge, tw=.028, bead=.004, lip=.02, ends=(False, True))]


def mantle(f, mat='accent', edge='trim', y0=1.505, y1=1.20, wide=.34, front=.20, folds=0, tw=.026, n=12, off=.0, cut=0.0):
    """A short cloak over the shoulders. Its sides go with the arms."""
    m = 60; s, h, e = rows(n, .34, tw, (False, True)); u = np.arange(m) / m * 2 * math.pi - math.pi; S, U = np.meshgrid(s, u, indexing='ij')
    k = np.sqrt(S); rx = .085 + (wide - .085) * k; rz = .085 + (front - .085) * k; r = 1 / np.sqrt((np.sin(U) / rx) ** 2 + (np.cos(U) / rz) ** 2)
    y = y0 - (y0 - y1) * S ** 1.5 * (1 - .10 * np.abs(np.sin(U))) - cut * bump(U, 0, .5) * S ** 1.5; r = r + off + folds * np.cos(U * 11) * step(.3, 1, S) + h[:, None] * .004
    P = np.stack([r * np.sin(U), y, -.02 + r * np.cos(U)], -1); cell = np.where((e[:-1] & e[1:])[:, None], edge, mat).astype(object) * np.ones((1, m), int)
    def w(v):
        x = step(.13, .27, np.abs(v[:, 0])) * .62; l = v[:, 0] > 0; c = 1 - x; return {'chest': c * step(1.15, 1.3, v[:, 1]), 'spine.2': c * (1 - step(1.15, 1.3, v[:, 1])), 'upperarm.l': x * l, 'upperarm.r': x * ~l}
    return [sheet(P, cell, w, True, lambda q: q * V(0, 1, 0) + V(0, -.3, 0), 'Body', 70)]


def mitre(y=1.735):
    """The hat of a bishop with the cut of the chess piece."""
    w = {'head': 1}
    def shape(p):
        q = p - V(0, y, 0); k = np.clip(q[..., 1] / .36, 0, 1); wide = .106 + .022 * np.sin(np.clip(k * 1.7, 0, 1) * math.pi) ; body_ = np.maximum(np.sqrt((q[..., 0] / (wide * np.sqrt(np.clip(1 - k ** 2.2, .0001, 1)))) ** 2 + (q[..., 2] / (.118 * np.sqrt(np.clip(1 - k ** 1.7, .0001, 1)))) ** 2) - 1, 0 * k) * .05
        d = (np.sqrt((q[..., 0] / (wide * np.sqrt(np.clip(1 - k ** 2.2, .0001, 1)))) ** 2 + (q[..., 2] / (.118 * np.sqrt(np.clip(1 - k ** 1.7, .0001, 1)))) ** 2) - 1) * .06; d = np.maximum(d, np.maximum(-q[..., 1], q[..., 1] - .352))
        c, s = math.cos(.62), math.sin(.62); a = c * (q[..., 0] - .055) - s * (q[..., 1] - .215); b = s * (q[..., 0] - .055) + c * (q[..., 1] - .215); cut = np.maximum(np.abs(a) - .0085, -.075 - b); return np.maximum(d, -cut)
    out = [sculpt(shape, (-.15, y - .012, -.14), (.15, y + .37, .14), .0095, 'cloth', w, 'Head')]
    for k in (-1, 1): out.append(tube([(0, y + .352 * q, k * (.1165 * math.sqrt(max(1 - q ** 1.7, 0)) + .0015)) for q in np.linspace(.04, .985, 18)], .0155, 'trim', w, 8, 'Head', flat=.30, up=X, caps=False))
    out.append(lathe([(.112, -.018), (.124, -.012), (.126, .010), (.124, .034), (.114, .040)], (0, y, 0), mat='trim', w=w, group='Head', n=40, squash=.93)); out.append(ball((0, y + .372, 0), .024, 'trim', w, 16, 'Head'))
    out += [ball((.114 * math.sin(a), y + .011, .124 * math.cos(a)), .0095, 'pearl', w, 10, 'Head') for a in np.arange(8) / 8 * 2 * math.pi]
    for k in (-1, 1): out.append(sheet([[(k * (.030 + d), y - .01 - .34 * t, -.118 - .035 * math.sin(t * 2.4)) for d in (-.019, .019)] for t in np.linspace(0, 1, 9)], 'accent', {'head': .4, 'chest': .6}, False, V(0, 1.6, 0), 'Head', 80))
    return out


def crozier(gem=True):
    out = [tube([(0, y, 0) for y in np.linspace(-1.02, .66, 9)], .0135, 'wood', None, 10, up=Z)]; a = np.linspace(0, 1, 40); ang = -math.pi / 2 * 0 + a * 2 * math.pi * 1.42; r = .115 * (1 - .74 * a)
    c = V(-.115 + .115, .82, 0); spiral = np.stack([c[0] + .0 - r * np.cos(ang) + .0 + .115 - .115 * 1, c[1] + r * np.sin(ang), 0 * a], 1); spiral += V(0, .655, 0) - spiral[0]
    path = np.concatenate([[(0, .60, 0)], spiral]); out.append(tube(path, np.linspace(.0145, .0085, len(path)), 'trim', None, 10, up=Z)); mid = spiral[-1]
    out += [lathe([(.014, .54), (.026, .555), (.018, .575), (.030, .60), (.016, .63)], mat='trim', n=16), lathe([(.014, -.10), (.021, -.095), (.021, .095), (.014, .10)], mat='leather', n=14), lathe([(.001, -1.06), (.016, -1.03), (.012, -.98)], mat='trim', n=12)]
    if gem: out.append(crystal(mid * V(0, 0, 0) + V(-.115 * 0 + spiral[:, 0].mean(), spiral[:, 1].mean() + .005, 0), .036, .052))
    return out


def crystal(at, r, h, n=6, mat='gem'):
    a = np.arange(n) / n * 2 * math.pi; P = np.array([[(k * math.cos(x), y, k * math.sin(x)) for x in a] for k, y in ((.0005, -h), (r, -h * .15), (r, h * .15), (.0005, h))]) + np.asarray(at, float)
    p = sheet(P, mat, None, True, None, smooth=5); c = p.v[p.f].mean(1) - np.asarray(at, float); nn = np.cross(p.v[p.f[:, 1]] - p.v[p.f[:, 0]], p.v[p.f[:, 3]] - p.v[p.f[:, 0]]); return p if (nn * c).sum() > 0 else p.flip()


def stole(P, f, mat='accent'):
    """Two bands that hang down in front of a gown."""
    out = []
    for k in (-1, 1):
        ys = np.r_[np.linspace(1.27, 1.06, 5), np.linspace(1.0, .33, 9)]; line = []
        for y in ys:
            x0 = k * (.060 + .030 * (1.47 - y)); row = []
            for d in (-.036, -.030, .030, .036):
                x = x0 + d
                if y > 1.055: u = math.asin(np.clip(x / .17, -1, 1)); z = float(f.torso.a[2] + f.torso.thick(y - .98, u) * math.cos(u)) + .052
                else:
                    i = int(np.abs(P[:, 0, 1] - y).argmin()); r = P[i]; j = np.argmin(np.abs(r[:, 0] - x) + (r[:, 2] < 0) * 9); z = r[j, 2] + .020
                row.append((x, y, z))
            line.append(row)
        line = np.array(line); 
        for _ in range(3): line[1:-1, :, 2] = (line[:-2, :, 2] + 2 * line[1:-1, :, 2] + line[2:, :, 2]) / 4
        cell = np.array([['trim', mat, 'trim']] * (len(ys) - 3) + [['trim'] * 3] * 2, object); w = lambda v: {b: q * (v[:, 1] < 1.055) + trunk(v).get(b, 0) * (v[:, 1] >= 1.055) for b, q in {**{b: 0 * v[:, 0] for b in trunk(v)}, **skirt(v)}.items()}
        out.append(sheet(line, cell, w, False, V(0, 1, -5), smooth=70))
    return out


def bishop():
    b = body(r=1, l=.35); f = fit(b); out = face(b) + bare(b, lambda n, c: np.char.startswith(n, 'hand') | (np.char.startswith(n, 'lowerarm') & (np.abs(c[:, 0]) > .62)), 'skin:Male', name='SuperHero')
    out += hair('Hair_Beard', 'whitehair')
    out += [plate(f.torso, .06, .50, lambda s, u, t: .020 + .010 * bump(u, 0, .8), trunk, n=14, m=52, mat='cloth', edge='cloth', tw=.01)]; r = robe(f, low=.03, wide=.40); out += r + stole(r[0].surface, f)
    out += both(sleeves(f)) + mantle(f, y0=1.525, y1=1.25, wide=.345, front=.225, folds=.004, off=.012) + [plate(f.neck, -.02, .060, lambda s, u, t: .010 + .020 * (1 - s), {'neck': .5, 'chest': .5}, n=5, m=36, mat='cloth', edge='trim', tw=.008, ends=(False, True))] + mitre() + belt(f, y=1.07, h=.05, mat='trim', off=.030) + held(f, 'r', crozier()); return b, out


# ------------------------------------------------ rook

def tower(y=1.50, r=.128, high=.335, w={'head': 1}, group='Head', merlons=7, eyes=True, mat='stone', bricks=True, n=70, flare=1.20):
    """A helmet like a tower: courses of stone, golden rings and battlements."""
    s = []; course = high * .118
    prof = [(r * .93, 0), (r * 1.04, .004), (r * 1.04, .022), (r * .985, .028)]; mats = ['trim', 'trim', 'trim']; yk = .028; body_top = high * .74
    k = 0
    while yk < body_top - .001:
        nxt = min(yk + course, body_top); a = r * (1.04 - .12 * (yk / body_top) ** .8); prof += [(a, yk + .003), (a, nxt - .003), (a - .0045, nxt - .0015), (a - .0045, nxt + .0015)]; mats += [mat, mat, mat, mat]; yk = nxt
    prof += [(r * 1.02, body_top + .002), (r * 1.10, body_top + .010), (r * 1.10, body_top + .024), (r * flare, body_top + .034), (r * flare, body_top + .050)]; mats += ['trim', 'trim', 'trim', mat, mat]
    c = V(0, y, .006); out = [lathe(prof, c, mat=mat, w=w, group=group, n=48, mats=mats[:len(prof) - 1], smooth=28)]
    inner, outer = r * (flare - .30), r * flare; y0, y1 = body_top + .050, high
    out.append(lathe([(outer, y0), (inner, y0), (inner, y0 - .03), (.001, y0 - .03)], c, mat='dark', w=w, group=group, n=48))
    for i in range(merlons):
        a0, a1 = (i + .20 - .5) / merlons * 2 * math.pi, (i + .80 - .5) / merlons * 2 * math.pi; a = np.linspace(a0, a1, 6); ring = lambda rr, yy: [(rr * math.sin(x), yy, rr * math.cos(x)) for x in a]
        g = np.array([ring(outer, y0 - .002), ring(outer, y1 - .004), ring(outer - .004, y1), ring(inner + .004, y1), ring(inner, y1 - .004), ring(inner, y0 - .002)]) + c; mid = g.mean((0, 1)); out.append(sheet(g, mat, w, False, mid, group, 25))
        for e in (0, -1):
            q = g[:, e]; cap = np.array([[q[0], q[5]], [q[1], q[4]], [q[2], q[3]]]); out.append(sheet(cap, mat, w, False, mid, group, 25))
    if bricks:
        # The joints between the stones.
        yk = .028; row = 0
        while yk < body_top - .001:
            nxt = min(yk + course, body_top); a = r * (1.04 - .12 * (yk / body_top) ** .8)
            for j in range(11):
                x = (j + (row % 2) * .5) / 11 * 2 * math.pi
                if eyes and abs((x + math.pi) % (2 * math.pi) - math.pi) < 1.0 and row in (3, 4): continue
                q = np.array([[((a + .0006) * math.sin(x + d), yy, (a + .0006) * math.cos(x + d)) for d in (-.013, .013)] for yy in (yk + .003, nxt - .003)]) + c; out.append(sheet(q, 'void', w, False, c * V(1, 0, 1) + V(0, q[0, 0, 1], 0), group))
            yk = nxt; row += 1
    if eyes:
        P = np.array([[(rr * math.sin(u), yy, rr * math.cos(u)) for u in np.arange(48) / 48 * 2 * math.pi - math.pi] for yy, rr in ((q, r * (1.04 - .12 * max(q / body_top, 0) ** .8)) for q in np.linspace(0, body_top, 24))]) + c; yy = P[:, :, 1]
        out.append(over(P, yy, None, y + body_top * .755, .0115, -.92, .92, .004, 'trim', w, m=16)); out += [over(P, yy, None, y + body_top * .755, .0075, k * .08, k * .86, .0075, 'void', w, m=10) for k in (-1, 1)]
        out.append(over(P, yy, None, y + body_top * .40, .055, -.075, .075, .004, 'trim', w)); out.append(over(P, yy, None, y + body_top * .40, .047, -.045, .045, .0075, 'void', w))
        for k in (-1, 1):
            for j in range(3): out.append(over(P, yy, None, y + body_top * (.30 + .09 * j), .0042, k * .30, k * .55, .003, 'void', w, m=6))
    return out


def axe(long=.72):
    out = [tube([(0, y, 0) for y in np.linspace(-.46, long + .10, 9)], .0165, 'wood', None, 10, up=Z), lathe([(.018, -.13), (.0225, -.12), (.0225, .13), (.018, .14)], mat='leather', n=14), lathe([(.001, -.54), (.016, -.51), (.026, -.48), (.018, -.45)], mat='trim', n=14)]
    out.append(lathe([(.018, long - .13), (.030, long - .12), (.034, long - .06), (.034, long + .06), (.030, long + .11), (.010, long + .14), (.001, long + .27)], mat='trim', n=16))
    for k in (-1, 1):
        t = np.linspace(-1, 1, 21); rows_ = []
        for x, wide, thick in ((.026, .055, .020), (.075, .060, .015), (.150, .105, .011), (.205, .150, .008), (.232, .168, .0012)):
            arc = .030 * (1 - t ** 2) * (x / .232) ** 2; rows_.append(np.stack([k * (x + arc - .030 * (x / .232) ** 2 * .3), long + t * wide, np.full(21, thick)], 1))
        g = np.array(rows_)
        for z in (1, -1): out.append(sheet(g * V(1, 1, z), np.repeat(np.array(['dark', 'dark', 'blade', 'blade'], object)[:, None], 20, 1), None, False, V(0, long, -5 * z), smooth=26))
        for e in (0, -1): out.append(sheet(np.stack([g[:, e], g[:, e] * V(1, 1, -1)], 1), 'dark', None, False, V(k * .1, long, 0), smooth=20))
    return out


def rook():
    b = body(); f = fit(b); out = under(b) + gloves(b)
    out += cuirass(f, off=.022, keel=.010, belly=.030, mat='steel') + faulds(f, count=3, flare=.075, y1=.88) + belt(f, h=.062, off=.036)
    out += both(pauldron(f, 1.24, bands=3) + armour_arm(f, cuff=.042, spike=.010) + armour_leg(f, wing=.030, ridge=.014) + sabaton(f) + tassets(f)) + gorget(f, h=.060, flare=.040) + tower(y=1.512, r=.121, high=.318, flare=1.26)
    out += cape(width=.44, bottom=.42, flare=.80, mat='accent') + held(f, 'r', axe()); return b, out


# ------------------------------------------------ queen and king

def circlet(y, r, high, points, w={'head': 1}, group='Crown', squash=.92, lean=.22, pearl=.011, cross=False, band=.030, tilt=0.0):
    """A crown with leaves and pearls."""
    m = points * 12; u = np.arange(m) / m * 2 * math.pi; s = np.linspace(0, 1, 9); c = V(0, y, .004); k = np.abs(((u * points / (2 * math.pi)) % 1) - .5) * 2; k = 1 - k
    tip = band + (high - band) * (.16 + .84 * np.abs(1 - k * 1.0) ** 1.9 if False else .16 + .84 * (1 - np.sin(k * math.pi / 2)) ** 1.15)
    S, U = np.meshgrid(s, u, indexing='ij'); yy = S * tip[None]; rr = r + lean * yy ** 1.25; P = np.stack([rr * np.sin(U) * squash, yy, rr * np.cos(U)], -1) + c; Q = np.stack([(rr - .005) * np.sin(U) * squash, yy, (rr - .005) * np.cos(U)], -1) + c
    ax = lambda q: q * V(0, 1, 0); out = [sheet(P, 'trim', w, True, ax, group, 40), sheet(Q, 'trim', w, True, None, group, 40)]; a = out[1]; mid = a.v[a.f].mean(1); nn = np.cross(a.v[a.f[:, 1]] - a.v[a.f[:, 0]], a.v[a.f[:, 3]] - a.v[a.f[:, 0]])
    if (nn * (mid * V(1, 0, 1))).sum() > 0: a.flip()
    for yy_ in (.003, band): out.append(lathe([(r - .002, yy_ - .005), (r + .006, yy_ - .003), (r + .006, yy_ + .003), (r - .002, yy_ + .005)], c, mat='trim', w=w, group=group, n=48, squash=squash))
    for i in range(points):
        a = i / points * 2 * math.pi; rt = r + lean * high ** 1.25; out.append(ball(c + V(rt * math.sin(a) * squash, high + pearl * .7, rt * math.cos(a)), pearl, 'pearl', w, 12, group)); a += math.pi / points
        out.append(ball(c + V((r + .004) * math.sin(a) * squash, band * .5 + .001, (r + .004) * math.cos(a)), .0085, 'pearl' if i % 2 else 'gem', w, 8, group))
    for p in out: p.name = 'Crown'
    return out


def collar(f, mat='accent', edge='trim'):
    """A high collar behind the head."""
    n, m = 9, 32; s, h, e = rows(n, .24, .012, (False, True)); u, _, eu = rows(m, .6, .012); S, U = np.meshgrid(s, (u * 2 - 1) * 2.15, indexing='ij'); r = .085 + .125 * S ** .8 + .012 * np.cos(U * 7) * S
    y = 1.485 + .225 * S * (.55 + .45 * np.cos(U * .62)); P = np.stack([r * np.sin(U) * 1.02, y, -.035 - r * np.cos(U) * .82], -1); cell = np.where((e[:-1] & e[1:])[:, None] | (eu[:-1] & eu[1:])[None], edge, mat).astype(object)
    return [sheet(P, cell, {'chest': 1}, False, V(0, 1.6, -.02), 'Body', 60)]


def sceptre(long=.62):
    out = [tube([(0, y, 0) for y in np.linspace(-.42, long, 8)], .0115, 'trim', None, 12, up=Z), lathe([(.012, -.09), (.0185, -.085), (.0185, .085), (.012, .09)], mat='accent', n=14), lathe([(.001, -.47), (.018, -.45), (.020, -.43), (.011, -.41)], mat='trim', n=14)]
    out.append(lathe([(.012, long - .07), (.026, long - .05), (.017, long - .02), (.034, long + .012), (.012, long + .030)], mat='trim', n=18)); out.append(crystal((0, long + .125, 0), .040, .088))
    for i in range(5):
        a = i / 5 * 2 * math.pi; d = V(math.cos(a), 0, math.sin(a)); t = np.linspace(0, 1, 9); out.append(tube([d * (.022 + .050 * math.sin(k * 2.5)) + Y * (long + .01 + .20 * k) for k in t], np.linspace(.0085, .003, 9), 'trim', None, 7, up=Z))
    return out


def queen():
    b = body('base/Superhero_Female_FullBody.gltf', l=.35); f = fit(b, True); out = face(b, 'skin:Female', 1.44) + bare(b, lambda n, c: np.char.startswith(n, 'hand'), 'skin:Female', name='Superhero')
    out += hair('Hair_Long', 'hair:2')
    out += bare(b, lambda n, c: np.isin(n, ['upperarm.l', 'upperarm.r', 'lowerarm.l', 'lowerarm.r', 'shoulder.l', 'shoulder.r', 'chest', 'neck', 'upperleg.l', 'upperleg.r', 'lowerleg.l', 'lowerleg.r']) & (c[:, 1] < 1.45) & (c[:, 1] > .2) & ~(np.isin(n, ['chest']) & (c[:, 1] < 1.35)), 'accent', name='Superhero')
    out += cuirass(f, off=.018, keel=.0, belly=.0, high=1.41, low=1.02, mat='steel')
    out += robe(f, low=.03, wide=.40, folds=11, mat='accent', gap=20, waist=1.035, off=.026, depth=.020, tail=.35) + belt(f, y=1.035, h=.044, mat='trim', off=.036) + tassets(f, y=.98, long=.22)[:1] * 0
    out += both(pauldron(f, .84, bands=2, ribs=1) + armour_arm(f, cuff=.020, upper=False) + armour_leg(f, wing=.014) + sabaton(f)) + collar(f) + [plate(f.neck, -.045, .022, lambda s, u, t: .007 + .035 * (1 - s) ** 1.5, {'neck': .4, 'chest': .6}, n=6, m=40, mat='trim', edge='trim', tw=.007)]
    out += circlet(1.722, .092, .150, 9) + held(f, 'r', sceptre()); return b, out


def beard(): return hair('Hair_Beard', 'hair:1', size=1.03)


def fur(f, thick=.052):
    """A collar of fur with black tails, thick like a rolled skin."""
    n, m = 14, 72; a = np.arange(m) / m * 2 * math.pi; b = np.arange(n) / n * 2 * math.pi; A, B = np.meshgrid(a, b, indexing='ij'); mid = np.stack([.172 * np.sin(A), 1.478 - .060 * np.cos(A) - .012 * np.cos(2 * A) - .055 * bump(np.abs(np.where(A > math.pi, A - 2 * math.pi, A)), 0, .42), -.028 + .150 * np.cos(A)], -1)
    out_ = np.stack([np.sin(A), 0 * A, np.cos(A)], -1); r = thick * (1 + .10 * np.sin(A * 23 + 3 * B) * np.sin(B * 3 + A * 9) + .10 * bump(np.abs(np.where(A > math.pi, A - 2 * math.pi, A)), 0, .5)); up = V(0, 1, 0)
    P = mid + (r * np.cos(B))[..., None] * out_ + (r * np.sin(B) * 1.25)[..., None] * up; g = np.concatenate([P, P[:1]], 0); s = sheet(g, 'fur', {'chest': 1}, True, None, 'Body', 80); near = mid[np.repeat(np.arange(m), n), 0]
    f_ = s.f; nn = np.cross(s.v[f_[:, 1]] - s.v[f_[:, 0]], s.v[f_[:, 3]] - s.v[f_[:, 0]]); s = s if (nn * (s.v[f_].mean(1) - near)).sum() > 0 else s.flip(); out = [s]
    for i in range(26):
        j, k = int((i + .5) / 26 * m), (0, 2, 13, 1)[i % 4]; t = ball((0, 0, 0), 1, 'void', {'chest': 1}, 8, stretch=(.0065, .021, .0065)); t.v = t.v + P[j, k] + out_[j, k] * .003; out.append(t)
    return out


def tabard(f, mat='accent', edge='trim', y0=1.02, y1=.40, wide=.105):
    n, m = 12, 8; s, h, e = rows(n, y0 - y1, .016, (False, True)); u, _, eu = rows(m, wide * 2, .012); S, U = np.meshgrid(s, u * 2 - 1, indexing='ij'); y = y0 - (y0 - y1) * S - .05 * (1 - np.abs(U)) * S ** 3; z = f.hips.a[2] + float(f.hips.thick(.12, 0.0)) + .062 + .060 * S + .008 * np.cos(U * 5) * S
    P = np.stack([U * wide * (1 + .15 * S), y, z - .02 * U ** 2], -1); cell = np.where((e[:-1] & e[1:])[:, None] | (eu[:-1] & eu[1:])[None], edge, mat).astype(object); return [sheet(P, cell, skirt, False, V(0, .7, -5), smooth=70)]


def king():
    b = body(); f = fit(b); out = under(b, 1.50) + gloves(b) + face(b) + beard() + hair('Hair_SimpleParted', 'hair:1')
    out += cuirass(f, off=.016, flutes=18, mat='steel') + gorget(f, h=.050, mat='trim') + faulds(f, count=3, flare=.055, y1=.90) + belt(f, h=.050, mat='trim', off=.032) + tabard(f)
    out += both(pauldron(f, 1.06, ribs=1) + armour_arm(f, cuff=.034) + armour_leg(f) + sabaton(f)) + fur(f)
    out += cape(width=.50, bottom=.05, flare=1.10, sweep=.34, clasp=False)
    c = circlet(1.752, .098, .095, 8, lean=.30, pearl=.010); w = {'head': 1}
    for a in (0, math.pi / 2): out.append(tube([(math.sin(a) * .098 * k * .92, 1.775 + .115 * math.sqrt(max(1 - k * k, 0)), .004 + math.cos(a) * .098 * k) for k in np.linspace(-1, 1, 17)], .0065, 'trim', w, 8, 'Crown', up=X if a == 0 else Z))
    top = V(0, 1.892, .004); out += [ball(top, .016, 'trim', w, 14, 'Crown'), tube([top + Y * k for k in (.01, .075)], .0075, 'trim', w, 8, 'Crown', up=Z), tube([top + Y * .050 + X * k for k in (-.026, .026)], .0075, 'trim', w, 8, 'Crown', up=Z), ball(top + Y * .050 + Z * .006, .0075, 'gem', w, 8, 'Crown')]
    cap = lathe([(.092, .02), (.098, .05), (.080, .100), (.045, .122), (.001, .128)], (0, 1.752, .004), mat='accent', w=w, group='Crown', n=28, squash=.92); out.append(cap); out += c
    out += held(f, 'r', sword(1.12, .066, .15, .20)); return b, out
