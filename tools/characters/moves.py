# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Movements: takes them from the three libraries and puts them on our bodies."""
from forge import *

LIB = {}
def library(which):
    if which not in LIB:
        LIB[which] = {'kay': lambda: KAY, 'one': lambda: Gltf(os.path.join(SRC, 'ual/AnimationLibrary_Godot_Standard.gltf')), 'two': lambda: Gltf(os.path.join(SRC, 'ual/UAL2_Standard.glb'))}[which]()
    return LIB[which]
ONE = {'hips': 'DEF-hips', 'spine': 'DEF-spine.001', 'spine.2': 'DEF-spine.002', 'chest': 'DEF-spine.003', 'neck': 'DEF-neck', 'head': 'DEF-head'}
TWO = {v: k for k, v in BONES.items() if not k.startswith(('index', 'middle', 'ring', 'pinky', 'thumb', 'ball_leaf'))}
KEY = {'hips': 'hips', 'spine': 'spine', 'chest': 'chest', 'head': 'head'}
for s_ in 'lr':
    S_ = s_.upper()
    ONE |= {f'shoulder.{s_}': f'DEF-shoulder.{S_}', f'upperarm.{s_}': f'DEF-upper_arm.{S_}', f'lowerarm.{s_}': f'DEF-forearm.{S_}', f'hand.{s_}': f'DEF-hand.{S_}', f'upperleg.{s_}': f'DEF-thigh.{S_}', f'lowerleg.{s_}': f'DEF-shin.{S_}', f'foot.{s_}': f'DEF-foot.{S_}', f'toes.{s_}': f'DEF-toe.{S_}'}
    KEY |= {f'{b}.{s_}': f'{b}.{s_}' for b in ('upperarm', 'lowerarm', 'hand', 'upperleg', 'lowerleg', 'foot', 'toes')}
NAMES = {'kay': KEY, 'one': ONE, 'two': TWO}


def slerp(a, b, k):
    d = (a * b).sum(-1, keepdims=True); b = np.where(d < 0, -b, b); q = a + (b - a) * k; return q / np.linalg.norm(q, axis=-1, keepdims=True)


class Clip:
    """One movement: how every node is turned and placed at a time."""
    def __init__(s, which, name):
        g = s.g = library(which); s.which = which; a = next(x for x in g.j['animations'] if x['name'] == name); s.tr = {}
        for c in a['channels']:
            sm = a['samplers'][c['sampler']]; s.tr[(c['target']['node'], c['target']['path'])] = (g.get(sm['input']).astype(float), g.get(sm['output']).astype(float), sm.get('interpolation', 'LINEAR'))
        s.long = max(t[-1] for t, _, _ in s.tr.values())
    def nodes(s, t):
        out = {}; g = s.g
        def val(i, path, rest):
            if (i, path) not in s.tr: return np.asarray(rest, float)
            ts, v, _ = s.tr[(i, path)]; k = np.clip(np.searchsorted(ts, t) - 1, 0, max(len(ts) - 2, 0)); 
            if len(ts) == 1: return v[0]
            f = np.clip((t - ts[k]) / max(ts[k + 1] - ts[k], 1e-6), 0, 1); return slerp(v[k], v[k + 1], f) if path == 'rotation' else v[k] * (1 - f) + v[k + 1] * f
        def go(i, parent):
            n = g.nodes[i]; m = np.eye(4); m[:3, :3] = quat(val(i, 'rotation', n.get('rotation', [0, 0, 0, 1]))) * val(i, 'scale', n.get('scale', [1, 1, 1])); m[:3, 3] = val(i, 'translation', n.get('translation', [0, 0, 0])); out[i] = parent @ m
            for c in n.get('children', []): go(c, out[i])
        for r in g.j['scenes'][0]['nodes']: go(r, np.eye(4))
        return out


def straight(m):
    u, _, vt = np.linalg.svd(m[:3, :3]); return u @ vt


def turns(clip, t):
    """How much every bone is turned away from the T-pose, in the world, and how the hips have moved, in lengths of a leg."""
    g = clip.g; rest = world(g); now = clip.nodes(t); names = NAMES[clip.which]; d = {}
    for b, n in names.items():
        i = g.by[n]; d[b] = straight(now[i]) @ straight(rest[i]).T
    h, foot = g.by[names['hips']], g.by[names['foot.l']]; leg = rest[g.by[names['upperleg.l']]][1, 3] - rest[foot][1, 3]
    if clip.which == 'kay': d['spine.2'] = d['chest']; d['neck'] = d['chest']; d['shoulder.l'] = d['shoulder.r'] = d['chest']
    return d, (now[h][:3, 3] - rest[h][:3, 3]), leg


def skeleton(at, d, move):
    """The place and direction of every bone of ours."""
    m = {'root': np.eye(4)}
    for b in ORDER[1:]:
        p = PARENT[b]; e = np.eye(4)
        own = b if b in d else p; r = d.get(b, d.get(p, np.eye(3))); d.setdefault(b, r); e[:3, :3] = r @ axes(b)
        here, there = at.get(b, at.get(b.replace('slot', ''))), at.get(p, V(0, 0, 0))
        e[:3, 3] = (here + move) if b == 'hips' else m[p][:3, 3] + d.get(p, np.eye(3)) @ (here - there); m[b] = e
    return m


def bend(at, m, v, w):
    """Where points of the body are when the bones are at `m`."""
    out = np.zeros_like(v); tot = np.zeros(len(v))
    for b, k in w.items():
        r = m[b][:3, :3] @ axes(b).T; out += k[:, None] * ((v - at[b]) @ r.T + m[b][:3, 3]); tot += k
    return out / np.maximum(tot, 1e-6)[:, None]
