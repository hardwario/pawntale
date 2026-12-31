# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes armour that fits a body. Runs inside Blender. All lengths are in metres, y is up, z is forward (as in glTF)."""
import os, sys, math
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from glb import Gltf
from mathutils.bvhtree import BVHTree
from mathutils import Vector

# The models of others that the figures are made from, see README.md.
SRC = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', 'target', 'characters')
RAD = math.pi / 180
V = lambda *a: np.array(a, float)
X, Y, Z = V(1, 0, 0), V(0, 1, 0), V(0, 0, 1)
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def step(a, b, x):
    k = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


def bump(x, at, wide):
    return np.exp(-((np.asarray(x, float) - at) / wide) ** 2)


# ---------------------------------------------------------------- skeleton

BONES = {'pelvis': 'hips', 'spine_01': 'spine', 'spine_02': 'spine.2', 'spine_03': 'chest', 'neck_01': 'neck', 'Head': 'head'}
for s in 'lr':
    BONES |= {f'clavicle_{s}': f'shoulder.{s}', f'upperarm_{s}': f'upperarm.{s}', f'lowerarm_{s}': f'lowerarm.{s}',
              f'hand_{s}': f'hand.{s}', f'thigh_{s}': f'upperleg.{s}', f'calf_{s}': f'lowerleg.{s}',
              f'foot_{s}': f'foot.{s}', f'ball_{s}': f'toes.{s}', f'ball_leaf_{s}': f'toes.{s}'}
    for f in ('index', 'middle', 'ring', 'pinky', 'thumb'):
        for i in range(1, 6):
            BONES[f'{f}_0{i}_{s}'] = f'hand.{s}'
        BONES[f'{f}_04_leaf_{s}'] = f'hand.{s}'
PARENT = {'hips': 'root', 'spine': 'hips', 'spine.2': 'spine', 'chest': 'spine.2', 'neck': 'chest', 'head': 'neck',
          'cape.1': 'chest', 'wind.1': 'cape.1', 'cape.2': 'wind.1', 'wind.2': 'cape.2', 'cape.3': 'wind.2', 'wind.3': 'cape.3'}
# The line that a cape follows: its three hinges and its end.
CAPE = np.array([(0, 1.47, -.135), (0, 1.05, -.18), (0, .63, -.25), (0, .16, -.32)])
for s in 'lr':
    PARENT |= {f'shoulder.{s}': 'chest', f'upperarm.{s}': f'shoulder.{s}', f'lowerarm.{s}': f'upperarm.{s}',
               f'hand.{s}': f'lowerarm.{s}', f'handslot.{s}': f'hand.{s}', f'upperleg.{s}': 'hips',
               f'lowerleg.{s}': f'upperleg.{s}', f'foot.{s}': f'lowerleg.{s}', f'toes.{s}': f'foot.{s}'}
ORDER = ['root'] + list(PARENT)


def quat(q):
    x, y, z, w = q
    return np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                     [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                     [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])


def turn(axis, angle):
    axis = unit(np.asarray(axis, float)); s = math.sin(angle / 2)
    return quat([*(axis * s), math.cos(angle / 2)])


def world(g, pose={}):
    """The place of every node. `pose` adds a rotation in the own axes of a node."""
    out = {}
    def go(i, parent):
        n = g.nodes[i]; m = np.eye(4)
        r = quat(n.get('rotation', [0, 0, 0, 1]))
        if n.get('name') in pose: r = r @ pose[n['name']]
        m[:3, :3] = r * np.array(n.get('scale', [1, 1, 1])); m[:3, 3] = n.get('translation', [0, 0, 0])
        out[i] = parent @ m
        for c in n.get('children', []): go(c, out[i])
    for r in g.j['scenes'][0]['nodes']: go(r, np.eye(4))
    return out


KAY = Gltf(os.path.join(SRC, 'kay.glb'))


AXES = {}


def axes(bone):
    """How the bones of the first characters are turned in the T-pose. Movements and weapons depend on it."""
    if bone not in AXES: AXES[bone] = axes_(bone)
    return AXES[bone]


def axes_(bone):
    m = world(KAY)
    name = {'spine.2': 'spine', 'neck': 'head', 'shoulder.l': 'upperarm.l', 'shoulder.r': 'upperarm.r'}.get(bone, bone)
    return m[KAY.by[name]][:3, :3] if name in KAY.by else np.eye(3)


# ---------------------------------------------------------------- shapes

class Part:
    """Points, faces, places in the picture (in metres), materials and bones."""
    def __init__(s, v, f, uv, mat, w, group='Body', smooth=38):
        s.v = np.asarray(v, float).reshape(-1, 3); s.f = np.asarray(f, int).reshape(-1, 4)
        s.uv = np.asarray(uv, float).reshape(-1, 4, 2)
        s.mat = np.array([mat] * len(s.f)) if isinstance(mat, str) else np.asarray(mat)
        s.w = w; s.group = group; s.smooth = smooth; s.unwrap = False; s.name = ''; s.twin = None

    def weights(s):
        w = s.w(s.v) if callable(s.w) else s.w
        return {b: np.broadcast_to(np.asarray(k, float), len(s.v)).copy() for b, k in w.items()}

    def flip(s):
        s.f = s.f[:, ::-1].copy(); s.uv = s.uv[:, ::-1].copy()
        # A triangle is a face whose last point is -1.
        t = s.f[:, 0] < 0
        s.f[t] = np.roll(s.f[t], -1, axis=1); s.uv[t] = np.roll(s.uv[t], -1, axis=1)
        return s

    def moved(s, m, t=(0, 0, 0)):
        m = np.asarray(m, float); s.v = s.v @ m.T + np.asarray(t, float)
        return s.flip() if np.linalg.det(m) < 0 else s

    def mirror(s):
        """The same for the other side of the body."""
        other = lambda n: n[:-1] + {'l': 'r', 'r': 'l'}[n[-1]] if n[-2:] in ('.l', '.r') else n
        w = {other(b): k for b, k in s.weights().items()}
        p = Part(s.v * V(-1, 1, 1), s.f, s.uv, s.mat, w, s.group.replace('Left', '?').replace('Right', 'Left').replace('?', 'Right'), s.smooth)
        p.unwrap = s.unwrap; p.name = s.name; p.twin = s
        return p.flip()


def sheet(p, mat='steel', w=None, closed=False, out=None, group='Body', smooth=38):
    """A surface through a grid of points: rows, columns. `out` is a point inside, so that the front looks away from it.
    `mat` is one material or one for every cell."""
    p = np.asarray(p, float); r, c, _ = p.shape
    if closed: p = np.concatenate([p, p[:, :1]], 1)
    cc = p.shape[1]
    du = np.linalg.norm(np.diff(p, axis=1), axis=2).mean(0); dv = np.linalg.norm(np.diff(p, axis=0), axis=2).mean(1)
    u, v = np.r_[0, np.cumsum(du)], np.r_[0, np.cumsum(dv)]
    i, j = np.meshgrid(np.arange(r - 1), np.arange(cc - 1), indexing='ij'); i, j = i.ravel(), j.ravel()
    n = lambda a, b: a * c + b % c
    f = np.stack([n(i, j), n(i, j + 1), n(i + 1, j + 1), n(i + 1, j)], 1)
    uv = np.stack([np.stack([u[b], v[a]], 1) for a, b in ((i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j))], 1)
    m = mat if isinstance(mat, str) else np.asarray(mat).reshape(r - 1, cc - 1).ravel()
    s = Part(p[:, :c].reshape(-1, 3), f, uv, m, w or {'hips': 1}, group, smooth)
    if out is not None:
        a, b, d = s.v[f[:, 0]], s.v[f[:, 1]], s.v[f[:, 3]]
        n = np.cross(b - a, d - a); mid = s.v[f].mean(1)
        away = mid - (out(mid) if callable(out) else np.asarray(out, float))
        if (n * away).sum() < 0: s.flip()
    return s


def lathe(profile, at=(0, 0, 0), up=Y, front=Z, n=32, mat='steel', w=None, squash=1.0, group='Body', smooth=38, mats=None):
    """Turns a profile (radius, height) around an axis."""
    up = unit(np.asarray(up, float)); front = np.asarray(front, float); front = unit(front - up * (front @ up)); side = np.cross(up, front)
    pr = np.asarray(profile, float); a = np.arange(n) / n * 2 * math.pi
    d = np.cos(a)[:, None] * front + np.sin(a)[:, None] * side * squash
    p = np.asarray(at, float) + pr[:, 1, None, None] * up + pr[:, 0, None, None] * d[None]
    m = mat if mats is None else np.repeat(np.array(mats)[:, None], n, 1)
    s = sheet(p, m, w, True, None, group, smooth)
    # Which way it looks: the outside is to the right of the profile when it goes up.
    area = 0.5 * np.sum(pr[:-1, 0] * pr[1:, 1] - pr[1:, 0] * pr[:-1, 1]) + 0.5 * (pr[-1, 0] * pr[0, 1] - pr[0, 0] * pr[-1, 1])
    return s if area < 0 else s.flip()


def ball(at, r, mat='trim', w=None, n=14, group='Body', stretch=(1, 1, 1)):
    a = np.linspace(-math.pi / 2, math.pi / 2, max(6, n // 2 + 1))
    p = lathe(np.stack([np.maximum(np.cos(a), 1e-3) * r, np.sin(a) * r], 1), n=n, mat=mat, w=w, group=group, smooth=80)
    p.v = p.v * np.asarray(stretch) + np.asarray(at, float)
    return p


def tube(path, r, mat='trim', w=None, n=10, group='Body', flat=1.0, up=Y, caps=True):
    """A round bar along a path; `r` is one radius or one for every point."""
    path = np.asarray(path, float); r = np.broadcast_to(np.asarray(r, float), len(path))
    if caps:
        path = np.concatenate([path[:1], path, path[-1:]]); r = np.r_[1e-4, r, 1e-4]
    t = unit(np.gradient(path, axis=0) + 1e-12); t[0], t[-1] = t[1], t[-2]
    side = np.cross(t, np.asarray(up, float)); bad = np.linalg.norm(side, axis=1) < 1e-3; side[bad] = np.cross(t[bad], X)
    side = unit(side); top = np.cross(side, t); a = np.arange(n) / n * 2 * math.pi
    p = path[:, None] + r[:, None, None] * (np.cos(a)[None, :, None] * side[:, None] + flat * np.sin(a)[None, :, None] * top[:, None])
    mid = path.mean(0)
    s = sheet(p, mat, w, True, None, group, 50)
    # Checked against the middle line.
    f = s.f; nrm = np.cross(s.v[f[:, 1]] - s.v[f[:, 0]], s.v[f[:, 3]] - s.v[f[:, 0]])
    near = path[np.repeat(np.arange(len(path) - 1), n)]
    if (nrm * (s.v[f].mean(1) - near)).sum() < 0: s.flip()
    return s


def sculpt(shape, low, high, cell, mat='steel', w=None, group='Body', paint=None):
    """A surface around everything where `shape` is negative, as in the game."""
    low, high = np.asarray(low, float), np.asarray(high, float); n = np.ceil((high - low) / cell).astype(int) + 1
    ax = [low[i] + np.arange(n[i]) * cell for i in range(3)]
    g = np.stack(np.meshgrid(*ax, indexing='ij'), -1); d = shape(g)
    total, count = np.zeros((*(n - 1), 3)), np.zeros(n - 1)
    corner = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    cut = lambda a, c: a[c[0]:n[0] - 1 + c[0], c[1]:n[1] - 1 + c[1], c[2]:n[2] - 1 + c[2]]
    for a in corner:
        for axis in range(3):
            if a[axis]: continue
            b = tuple(1 if i == axis else a[i] for i in range(3)); da, db = cut(d, a), cut(d, b); on = (da < 0) != (db < 0)
            k = np.where(on, da / np.where(on, da - db, 1), 0)[..., None]
            total += np.where(on[..., None], cut(g, a) + (cut(g, b) - cut(g, a)) * k, 0); count += on
    has = count > 0; index = np.full(n - 1, -1); index[has] = np.arange(has.sum()); v = total[has] / count[has][:, None]
    faces = []
    for axis in range(3):
        o1, o2 = [(1, 2), (2, 0), (0, 1)][axis]
        core = [slice(1, n[i] - 1) for i in range(3)]; core[axis] = slice(0, n[axis] - 1)
        nxt = list(core); nxt[axis] = slice(1, n[axis])
        a, b = d[tuple(core)] < 0, d[tuple(nxt)] < 0; at = np.argwhere(a != b); inside = a[a != b]
        base = at + np.array([0 if i == axis else 1 for i in range(3)])
        def cellat(i, j):
            q = base.copy(); q[:, o1] -= i; q[:, o2] -= j
            return index[q[:, 0], q[:, 1], q[:, 2]]
        q = np.stack([cellat(0, 0), cellat(1, 0), cellat(1, 1), cellat(0, 1)], 1)
        q[~inside] = q[~inside][:, ::-1]; faces.append(q)
    f = np.concatenate(faces); f = f[(f >= 0).all(1)]
    p = Part(v, f, np.zeros((len(f), 4, 2)), mat if isinstance(mat, str) else 'steel', w or {'hips': 1}, group, 60)
    if paint: p.mat = np.asarray(paint(v[f].mean(1)))
    p.unwrap = True
    return p


def join(a, b, k):
    h = np.maximum(k - np.abs(a - b), 0) / k
    return np.minimum(a, b) - h * h * k / 4


def carve(a, b, k): return -join(-a, b, k)


def cone(p, a, b, ra, rb):
    a, b = np.asarray(a, float), np.asarray(b, float); ab = b - a
    t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * ab, axis=-1) - (ra + (rb - ra) * t)


def egg(p, at, r, angle=0.0):
    q = p - np.asarray(at, float); c, s = math.cos(-angle), math.sin(-angle)
    q = np.stack([c * q[..., 0] - s * q[..., 1], s * q[..., 0] + c * q[..., 1], q[..., 2]], -1); r = np.asarray(r, float)
    k0, k1 = np.linalg.norm(q / r, axis=-1), np.linalg.norm(q / (r * r), axis=-1)
    return np.where(k1 > 1e-9, k0 * (k0 - 1) / np.maximum(k1, 1e-9), -r.min())


def mane(p):
    back = [(-.03, .96), (.09, .93), (.19, .8), (.255, .62), (.28, .44), (.26, .3)]; m = None
    for a, b in zip(back, back[1:]):
        c = cone(p, (a[0] - .035, a[1] - .02, 0), (b[0] - .035, b[1] - .02, 0), .045, .045); m = c if m is None else np.minimum(m, c)
    return m + .012 * np.sin(np.arctan2(p[..., 1] - .62, p[..., 0] + .1) * 26)


def horse(p, crest=True):
    """The knight of the chess set, looking towards -x."""
    p = p * V(1, 1, 1); p[..., 2] = np.abs(p[..., 2])
    d = cone(p, (.02, .2, 0), (.105, .42, 0), .205, .175)
    d = join(d, cone(p, (.105, .42, 0), (.075, .68, 0), .175, .135), .1)
    d = join(d, cone(p, (.075, .68, 0), (-.01, .85, 0), .135, .105), .08)
    d = join(d, egg(p, (-.09, .32, 0), (.13, .17, .125), .3), .1)
    d = join(d, cone(p, (-.04, .83, 0), (-.27, .62, 0), .11, .072), .06)
    d = join(d, egg(p, (-.08, .72, .045), (.115, .105, .075), .7), .05)
    d = join(d, egg(p, (-.305, .595, 0), (.075, .066, .068), .75), .04)
    d = carve(d, cone(p, (-.36, .545, .1), (-.235, .585, .1), .045, .03), .025)
    d = carve(d, egg(p, (-.335, .625, .068), (.022, .014, .022), .9), .015)
    d = carve(d, egg(p, (-.115, .8, .118), (.045, .032, .04), .7), .03)
    d = join(d, egg(p, (-.118, .795, .088), (.027, .027, .02), 0), .006)
    d = join(d, cone(p, (0, .9, .06), (-.025, 1.04, .078), .042, .008), .03)
    d = carve(d, cone(p, (-.04, .93, .075), (-.05, 1.01, .085), .018, .006), .015)
    return join(d, mane(p), .025) if crest else d


# ---------------------------------------------------------------- bodies

class Body:
    """A body from the free packs, with closed hands, and tables of how thick it is everywhere."""
    def __init__(s, file, grip={'l': 1, 'r': 1}):
        g = Gltf(os.path.join(SRC, file)); s.g = g; rest = world(g); s.at = {}
        for n, i in g.by.items():
            if n in BONES and not n.startswith(('index', 'middle', 'ring', 'pinky', 'thumb', 'ball_leaf')): s.at[BONES[n]] = rest[i][:3, 3]
        pose = {}
        for side in 'lr':
            k = grip[side]
            for f in ('index', 'middle', 'ring', 'pinky'):
                for i, a in ((1, 72), (2, 88), (3, 60)): pose[f'{f}_0{i}_{side}'] = turn(X, a * k * RAD)
            pose[f'thumb_01_{side}'] = turn(X, 18 * k * RAD) @ turn(Z, (30 if side == 'l' else -30) * k * RAD)
            pose[f'thumb_02_{side}'] = turn(X, 42 * k * RAD); pose[f'thumb_03_{side}'] = turn(X, 30 * k * RAD)
        now = world(g, pose); s.parts = {}
        for i, n in enumerate(g.nodes):
            if 'mesh' not in n: continue
            skin = g.j['skins'][n['skin']]; inv = g.get(skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
            names = [g.nodes[j]['name'] for j in skin['joints']]; mats = np.stack([now[j] for j in skin['joints']]) @ inv
            for k, pr in enumerate(g.j['meshes'][n['mesh']]['primitives']):
                a = pr['attributes']; v = g.get(a['POSITION']).astype(float); jo = g.get(a['JOINTS_0']).astype(int); we = g.get(a['WEIGHTS_0']).astype(float)
                we /= we.sum(1, keepdims=True); m = (mats[jo] * we[..., None, None]).sum(1)
                v = np.einsum('nij,nj->ni', m[:, :3, :3], v) + m[:, :3, 3]
                uv = g.get(a['TEXCOORD_0']).astype(float); uv[:, 1] = 1 - uv[:, 1]; f = g.get(pr['indices']).reshape(-1, 3).astype(int)
                bones = {}
                for col in range(4):
                    for b in np.unique(jo[:, col]):
                        on = jo[:, col] == b; t = BONES.get(names[b], 'hips'); bones.setdefault(t, np.zeros(len(v)))[on] += we[on, col]
                # Points that only differ in their place in the picture are the same point.
                key, first, back = np.unique(np.round(v, 5), axis=0, return_index=True, return_inverse=True); back = back.reshape(-1)
                fuv = np.concatenate([uv[f], np.zeros((len(f), 1, 2))], 1); f4 = np.concatenate([back[f], np.full((len(f), 1), -1)], 1)
                p = Part(v[first], f4, fuv, g.j['materials'][pr['material']]['name'], {b: w[first] for b, w in bones.items()}, smooth=75)
                p.raw = True; p.name = n['name'] + (f'.{k}' if k else ''); s.parts[p.name] = p

        for i in range(3): s.at[f'cape.{i + 1}'] = s.at[f'wind.{i + 1}'] = CAPE[i].copy()

    def main(s):
        """Which bone moves each face, and the corners of the faces."""
        v, f, b = [], [], []; off = 0
        for p in s.parts.values():
            w = p.weights(); names = list(w); arr = np.stack([w[n] for n in names]); best = np.array(names)[arr.argmax(0)]
            v.append(p.v); f.append(p.f[:, :3] + off); b.append(best[p.f[:, 0]]); off += len(p.v)
        return np.concatenate(v), np.concatenate(f), np.concatenate(b)

    def region(s, *bones):
        v, f, b = s.main(); on = np.isin(b, bones)
        return BVHTree.FromPolygons([tuple(x) for x in v], [tuple(int(i) for i in t) for t in f[on]])


class Limb:
    """A part of the body, described by its thickness around a straight line."""
    def __init__(s, tree, a, b, front, reach=(-.06, .06), limit=.45, soft=2.0, inside=None, grow=1):
        s.a = np.asarray(a, float); s.d = unit(np.asarray(b, float) - s.a); s.long = float(np.linalg.norm(np.asarray(b, float) - s.a))
        front = np.asarray(front, float); s.f = unit(front - s.d * (front @ s.d)); s.s = np.cross(s.f, s.d)
        s.t = np.arange(reach[0], s.long + reach[1] + .005, .01); s.n = 48; u = np.arange(s.n) / s.n * 2 * math.pi - math.pi
        r = np.zeros((len(s.t), s.n))
        for i, t in enumerate(s.t):
            for j, x in enumerate(u):
                dr = math.cos(x) * s.f + math.sin(x) * s.s; o = s.a + s.d * t; lim = limit if inside is None else min(limit, inside(o, dr))
                hit = tree.ray_cast(Vector(o + dr * lim), Vector(-dr), lim)
                r[i, j] = lim - hit[3] if hit[0] is not None else 0
        # Fills the holes from the neighbours, then takes the largest nearby and smooths it.
        for _ in range(40):
            empty = r <= .001
            if not empty.any(): break
            pad = np.pad(r, ((1, 1), (0, 0)), 'edge'); near = np.stack([pad[:-2], pad[2:], np.roll(r, 1, 1), np.roll(r, -1, 1)])
            cnt = (near > .001).sum(0); r = np.where(empty & (cnt > 0), near.sum(0) / np.maximum(cnt, 1), r)
        for _ in range(grow):
            pad = np.pad(r, ((1, 1), (0, 0)), 'edge'); r = np.maximum.reduce([r, pad[:-2], pad[2:], np.roll(r, 1, 1), np.roll(r, -1, 1)])
        k = np.exp(-.5 * (np.arange(-6, 7) / soft) ** 2); k /= k.sum()
        r = sum(w * np.roll(r, i - 6, 1) for i, w in enumerate(k)); pad = np.pad(r, ((6, 6), (0, 0)), 'edge')
        s.r = sum(w * pad[i:i + len(r)] for i, w in enumerate(k))

    def thick(s, t, u):
        x = np.clip((np.asarray(t, float) - s.t[0]) / .01, 0, len(s.t) - 1.001); y = (np.asarray(u, float) + math.pi) / (2 * math.pi) * s.n % s.n
        i, j = x.astype(int), y.astype(int) % s.n; a, b = x - i, y - y.astype(int); j2 = (j + 1) % s.n
        return (s.r[i, j] * (1 - b) + s.r[i, j2] * b) * (1 - a) + (s.r[i + 1, j] * (1 - b) + s.r[i + 1, j2] * b) * a

    def point(s, t, u, r):
        t, u, r = np.broadcast_arrays(np.asarray(t, float), np.asarray(u, float), np.asarray(r, float))
        return s.a + t[..., None] * s.d + r[..., None] * (np.cos(u)[..., None] * s.f + np.sin(u)[..., None] * s.s)


def rows(n, long, tw, both=(True, True)):
    """Distances along an edge-to-edge line: dense at the rolled edges. Returns the share, the height of the edge, whether
    it belongs to the edge."""
    e = [0, .5, 1.0] if tw > 0 else [0]
    a = np.array(e) * tw / long; start, end = (a[-1] if both[0] and tw > 0 else 0), (1 - a[-1] if both[1] and tw > 0 else 1)
    mid = np.linspace(start, end, n + 1); s = mid
    if both[0] and tw > 0: s = np.r_[a[:-1], s]
    if both[1] and tw > 0: s = np.r_[s, (1 - a[:-1])[::-1]]
    d = np.full(len(s), 9.0)
    if both[0]: d = np.minimum(d, s * long)
    if both[1]: d = np.minimum(d, (1 - s) * long)
    h = np.sqrt(np.clip(1 - ((d - tw / 2) / (tw / 2)) ** 2, 0, 1)) if tw > 0 else np.zeros(len(s))
    return s, np.clip(h, 0, 1), d < tw * 1.001 if tw > 0 else np.zeros(len(s), bool)


def plate(limb, t0, t1, off, w, u0=-180, u1=180, mat='steel', edge='trim', tw=.009, bead=.0028, n=10, m=None, group='Body', lip=.012,
          ends=(True, True), smooth=38, mats=None, pull=None):
    """A piece of armour around a limb, from `t0` to `t1` along it (numbers, or functions of the angle) and between two
    angles. `off(share, angle, t)` is how far it stands off the body."""
    whole = u1 - u0 >= 359.9; U0, U1 = u0 * RAD, u1 * RAD
    f0 = t0 if callable(t0) else (lambda u: np.full(np.shape(u), float(t0))); f1 = t1 if callable(t1) else (lambda u: np.full(np.shape(u), float(t1)))
    tm = .5 * (f0(np.array([0.0])) + f1(np.array([0.0])))[0]; size = float(np.mean(limb.thick(tm, np.linspace(U0, U1, 9)))) * (U1 - U0)
    m = int(round((m or max(8, (u1 - u0) / 10)) * .72)); n = max(2, int(round(n * .7)))
    if whole: u = np.linspace(U0, U1, m + 1)[:-1]; hu = np.zeros(m); eu = np.zeros(m, bool)
    else: su, hu, eu = rows(m, size, tw); u = U0 + (U1 - U0) * su
    long = abs(float(np.mean(f1(u) - f0(u)))); s, h, e = rows(n, long, tw, ends)
    S, Us = np.meshgrid(s, u, indexing='ij'); T = f0(Us) * (1 - S) + f1(Us) * S
    H = np.maximum(h[:, None], hu[None]) * bead; r = limb.thick(T, Us) + off(S, Us, T)
    P = limb.point(T, Us, r + H)
    if pull is not None: P = pull(P)
    E = np.maximum(e[:, None], eu[None])
    cell = np.where(E[:-1] & E[1:], edge, mat).astype(object) if not whole else np.where((e[:-1] & e[1:])[:, None], edge, mat).astype(object) * np.ones((1, len(u)), int)
    if not whole:
        a = (e[:-1] & e[1:])[:, None] | (eu[:-1] & eu[1:])[None]; cell = np.where(a, edge, mat).astype(object)
    if mats is not None:
        sm, um = .5 * (S[:-1] + S[1:]), .5 * (Us[:-1] + Us[1:])
        if not whole: sm, um = .5 * (sm[:, :-1] + sm[:, 1:]), .5 * (um[:, :-1] + um[:, 1:])
        cell = mats(cell, sm, um)
    # The edges are folded inwards, so that the plate looks thick.
    mid = limb.point(T, Us, np.maximum(r - lip, .004))
    if pull is not None: mid = pull(mid)
    if lip:
        P = np.concatenate([mid[:1], P, mid[-1:]], 0); cell = np.concatenate([cell[:1], cell, cell[-1:]], 0)
        if not whole:
            left = np.concatenate([mid[:1, :1], mid[:, :1], mid[-1:, :1]], 0); right = np.concatenate([mid[:1, -1:], mid[:, -1:], mid[-1:, -1:]], 0)
            P = np.concatenate([left, P, right], 1); cell = np.concatenate([cell[:, :1], cell, cell[:, -1:]], 1)
    axis = lambda q: limb.a + ((q - limb.a) @ limb.d)[:, None] * limb.d
    return sheet(P, cell, w, whole, axis, group, smooth)


def lames(limb, t0, t1, count, off, w, step_=.006, over=.25, **k):
    """Several plates that overlap like the scales of a fish. The upper one lies over the next."""
    long = (t1 - t0) / count; out = []
    for i in range(count):
        a, b = t0 + i * long, t0 + (i + 1 + over) * long
        out.append(plate(limb, a, b, (lambda i: lambda s, u, t: off(s, u, t) - i * 0 + step_ * (1 - s) * 0 + step_ * s)(i), w, **k))
    return out
