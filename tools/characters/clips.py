# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""The movements of the game: where each comes from, how fast it goes, and what keeps it on the floor."""
import moves
from forge import *
from moves import slerp, turns, Clip, straight

FPS = 30
KAY = lambda n, long, start=0.0: [(0, f'kay/{n}', start), (long, f'kay/{n}', start + long)]
LOOP = lambda n, long, speed=1.0: [(0, n, 0), (long / speed, n, long)]
STAFF = ('bishop', 'queen')

# Every line of a plan is a moment, a movement and the moment in it. Between two different movements one fades into the other.
IDLE = {'pawn': LOOP('two/Idle_Shield_Loop', 2.5), 'knight': LOOP('two/Idle_Shield_Loop', 2.5), 'rook': LOOP('one/Idle_Loop', 2.5), 'king': LOOP('one/Idle_Loop', 2.5), 'bishop': LOOP('one/Idle_Torch_Loop~', 1.25, .5), 'queen': LOOP('one/Idle_Torch_Loop~', 1.25, .5)}
CALM, STAND = dict(IDLE), LOOP('one/Idle_Loop', 2.5)
ALL = {
    'Walk': (LOOP('one/Walk_Formal_Loop', 1.333), 'floor'), 'Run': (LOOP('one/Sprint_Loop', .667), 'free'), 'Float': (KAY('Jump_Idle', 1.067), 'free'),
    'Kneel': ([(0, 'one/Fixing_Kneeling', 0), (.95, 'one/Fixing_Kneeling', .85)], 'floor'), 'KneelIdle': ([(0, 'one/Fixing_Kneeling', .85), (2, 'one/Fixing_Kneeling', 1.5), (4, 'one/Fixing_Kneeling', .85)], 'floor'),
    'HitA': (KAY('Hit_A', .667), 'floor'), 'HitB': (KAY('Hit_B', .867), 'floor'), 'Panic': (KAY('Cheer', 1.667), 'free'),
    'Fall': ([(0, 'two/Hit_Knockback', 0), (.8, 'two/Hit_Knockback', .83)], 'floor'), 'Collapse': (LOOP('one/Death01', 2.38), 'floor'),
}
SLICE = [(0, 'two/Sword_Regular_A', 0), (.30, 'two/Sword_Regular_A', .17), (.52, 'two/Sword_Regular_A', .33), (.70, 'two/Sword_Regular_A', .43), (.72, 'two/Sword_Regular_A_Rec', 0), (1.3, 'two/Sword_Regular_A_Rec', .8)]
THRUST = [(0, 'two/OverhandThrow', 0), (.35, 'two/OverhandThrow', .25), (.60, 'two/OverhandThrow', .50), (1.0, 'two/OverhandThrow', .83), (1.6, 'two/OverhandThrow', 1.33)]
SWEEP = [(0, 'two/Sword_Heavy_Combo', 1.12), (.45, 'two/Sword_Heavy_Combo', 1.55), (.90, 'two/Sword_Heavy_Combo', 1.80), (1.15, 'two/Sword_Heavy_Combo', 1.98), (1.35, 'two/Sword_Heavy_Combo', 2.10), (1.85, 'one/Idle_Loop', 0)]
CRUSH = [(0, 'two/Sword_Heavy_Combo', 1.30), (.62, 'two/Sword_Heavy_Combo', 2.30), (.80, 'two/Sword_Heavy_Combo', 2.51), (.93, 'two/Sword_Heavy_Combo', 2.67), (1.9, 'two/Sword_Heavy_Combo', 3.60)]
RAISE, SHOOT, KICK = (KAY('Spellcast_Raise', 2.1), 'free'), (KAY('Spellcast_Shoot', .933), 'free'), (KAY('Unarmed_Melee_Attack_Kick', .933), 'floor')
OWN = {
    'pawn': {'Stab': (THRUST, 'floor'), 'Slice': (SLICE, 'floor'), 'Sweep': (SWEEP, 'floor')},
    'knight': {'Leap': (LOOP('two/NinjaJump_Idle_Loop', 2.0), 'free'), 'Slice': (SLICE, 'floor'), 'Sweep': (SWEEP, 'floor'), 'Raise': RAISE},
    'bishop': {'Shoot': SHOOT, 'Raise': RAISE},
    'rook': {'Crush': (CRUSH, 'floor'), 'Slice': (SLICE, 'floor'), 'Sweep': (SWEEP, 'floor'), 'Raise': RAISE},
    'queen': {'Raise': RAISE, 'Shoot': SHOOT, 'Kick': KICK},
    'king': {'Kick': KICK, 'Slice': (SLICE, 'floor'), 'Raise': RAISE},
}
LOOPS = ('Idle', 'Walk', 'Run', 'Float', 'Leap', 'KneelIdle', 'Panic')
VICTORY = 6.0


def plans(role): return Any({'Idle': (IDLE[role], 'free'), 'Victory': (None, 'free'), **ALL, **OWN[role]})


class Any(dict):
    """Also takes a movement right from its source, to look at it."""
    def __missing__(s, n): return LOOP(n, Clip(*n.rstrip('~').split('/')).long), 'free'


def q_of(m):
    """The rotation of a matrix as x, y, z, w."""
    t = np.trace(m)
    if t > 0: s = math.sqrt(t + 1) * 2; q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m))); j, k = (i + 1) % 3, (i + 2) % 3; s = math.sqrt(max(1 + m[i, i] - m[j, j] - m[k, k], 1e-12)) * 2; q = [0] * 4; q[i] = s / 4; q[j] = (m[j, i] + m[i, j]) / s; q[k] = (m[k, i] + m[i, k]) / s; q[3] = (m[k, j] - m[j, k]) / s
    q = np.array(q); return q / np.linalg.norm(q)


def blend(a, b, k): return quat(slerp(q_of(a), q_of(b), k))


SRC_ = {}
def source(name, t, own_leg):
    """The turns of all bones at a moment of a source. `~` swaps left and right."""
    plain = name.rstrip('~'); which, n = plain.split('/'); c = SRC_.get(plain) or SRC_.setdefault(plain, Clip(which, n)); d, move, leg = turns(c, t); move = move * own_leg / leg
    if name.endswith('~'):
        M = np.diag([-1.0, 1, 1]); swap = lambda b: b[:-1] + {'l': 'r', 'r': 'l'}[b[-1]] if b[-2:] in ('.l', '.r') else b; d = {swap(b): M @ r @ M for b, r in d.items()}; move = move * V(-1, 1, 1)
    return d, move


def mix(a, b, k): return {n: blend(a[0][n], b[0].get(n, a[0][n]), k) for n in a[0]}, a[1] * (1 - k) + b[1] * k


def sample(plan, t, leg, fade=.16):
    i = max(0, min(len(plan) - 2, sum(t >= p[0] for p in plan) - 1)); (t0, n0, s0), (t1, n1, s1) = plan[i], plan[i + 1]
    if n0 != n1: k = np.clip((t - t0) / max(t1 - t0, 1e-6), 0, 1); return mix(source(n0, s0, leg), source(n1, s1, leg), k)
    return source(n0, s0 + (s1 - s0) * np.clip((t - t0) / (t1 - t0), 0, 1), leg)


def look(ahead, ref, to, up):
    """The turn that takes one direction to another and a second one as near as it can."""
    f = lambda a, b: np.stack([unit(a), unit(np.cross(a, b)), np.cross(unit(a), unit(np.cross(a, b)))], 1); return f(V(*to), V(*up)) @ f(V(*ahead), V(*ref)).T


def victory(role, t, leg):
    """The weapon goes up and stays there. No jumping around."""
    d, move = sample(IDLE[role], t % IDLE[role][-1][0], leg); k = float(step(0, .55, t)); sway = .03 * math.sin(t * 2.1); d = dict(d)
    lean = turn(X, -.10 * k); 
    for b in ('spine.2', 'chest', 'neck', 'shoulder.l', 'shoulder.r'): d[b] = lean @ d[b]
    d['head'] = turn(X, -.20 * k) @ d['head']
    arm = -X; weapon = Z; w = {'pawn': (-.05, 1, .10), 'knight': (.10, 1, .12), 'rook': (.30, 1, .05), 'king': (.12, 1, .15), 'bishop': (0, 1, .02), 'queen': (.12, 1, .06)}[role]
    up = {'upperarm.r': look(arm, weapon, (-.72, .55 + sway, .42), (0, -.4, 1)), 'lowerarm.r': look(arm, weapon, (-.12, .92, .38 + sway), (.2, -.1, 1))}
    if role in STAFF: up = {'upperarm.r': look(arm, weapon, (-.80, .10 + sway, .60), (0, .5, 1)), 'lowerarm.r': look(arm, weapon, (-.20, .60, .78), (0, .8, -.5))}
    up['hand.r'] = look(arm, weapon, (-.08, .42, .90), w)
    for b, r in up.items(): d[b] = blend(d[b], r, k)
    d['handslot.r'] = d['hand.r']; return d, move


def thrust(role, d, t, leg):
    """The legs lunge, the back turns with the arm, and the spear goes straight ahead."""
    still, _ = sample(IDLE[role], t, leg); back = float(step(.05, .34, t) * (1 - step(.42, .60, t))); out = float(step(.44, .60, t) * (1 - step(1.0, 1.5, t))); body = turn(Y, -.55 * back + .60 * out) @ turn(X, .12 * back + .42 * out); d = dict(d)
    for b, r in still.items():
        if not b.startswith(('hips', 'upperleg', 'lowerleg', 'foot', 'toes')): d[b] = r
    for b, k in (('spine', .35), ('spine.2', .7), ('chest', 1), ('shoulder.l', 1), ('shoulder.r', 1), ('upperarm.l', 1), ('lowerarm.l', 1), ('hand.l', 1)): d[b] = blend(np.eye(3), body, k) @ d[b]
    d['neck'] = blend(np.eye(3), body, .5) @ d['neck']; d['head'] = turn(X, .12 * out) @ d['head']; arm = -X; k = float(step(.05, .34, t) * (1 - step(1.0, 1.5, t))); go = float(step(.44, .60, t))
    aim = lambda a, b: tuple(unit(V(*a) * (1 - go) + V(*b) * go))
    want = {'upperarm.r': look(arm, Z, aim((-.42, -.45, -.80), (-.22, -.05, 1)), (0, .6, .8)), 'lowerarm.r': look(arm, Z, aim((.02, .02, 1), (.12, .04, 1)), (0, 1, .1)), 'handslot.r': look(Z, arm, aim((.02, -.02, 1), (.03, -.02, 1)), (0, -.6, .3))}
    want['hand.r'] = blend(want['lowerarm.r'], want['handslot.r'], .4)
    for b, r in want.items(): d[b] = blend(d.get(b, d['hand.r']), r, k)
    return d


def carry(role, name, d, t, leg):
    """Whoever has a staff holds it upright while walking."""
    if name == 'Stab': return thrust(role, d, t, leg)
    if role in STAFF and name == 'Walk':
        still, _ = sample(IDLE[role], t % IDLE[role][-1][0], leg)
        for b in ('shoulder.r', 'upperarm.r', 'lowerarm.r', 'hand.r'): d[b] = still[b]
        for b in d:
            if b.startswith(('upperleg', 'lowerleg', 'foot')): d[b] = blend(d[b], np.eye(3), .38)
    return d


def frames(role, name, at, points):
    """The place of every bone in every picture of a movement. `points` are places on the body with their weights."""
    plan, floor = plans(role)[name]; long = VICTORY if plan is None else plan[-1][0]; n = max(2, int(round(long * FPS)) + 1); ts = np.linspace(0, long, n); leg = at['upperleg.l'][1] - at['foot.l'][1]; out = []; v, w = points
    for t in ts:
        d, move = victory(role, t, leg) if plan is None else sample(plan, t, leg); d = carry(role, name, {k: np.array(r) for k, r in d.items()}, t, leg)
        m = moves.skeleton(at, d, move); p = moves.bend(at, m, v, w); low = p[:, 1].min(); move = move - V(0, low if floor == 'floor' else min(low, 0), 0); out.append((d, move))
    drapes = []
    for d, move in out: drapes.append(hang(at, moves.skeleton(at, dict(d), move), d))
    # A cape is lazy: it follows a little later and never jumps.
    a = np.unwrap(np.array(drapes), axis=0); pad = 4; loop = name in LOOPS; k = np.exp(-.5 * (np.arange(-pad, pad + 1) / 1.6) ** 2); k /= k.sum(); ext = np.concatenate([a[-1 - pad:-1], a, a[1:1 + pad]]) if loop and n > 2 * pad else np.pad(a, ((pad, pad), (0, 0)), 'edge'); a = sum(x * ext[i:i + n] for i, x in enumerate(k)); res = []
    for (d, move), angles in zip(out, a):
        m = moves.skeleton(at, dict(d), move); side, ahead = sides(d['chest']); p = m['chest'][:3, 3] + d['chest'] @ (at['cape.1'] - at['chest'])
        for i, q in enumerate(clear(angles, p, angles[0] < -.6)):
            r = np.stack([side, Y, ahead], 1) @ turn(X, q - REST[i]); d[f'cape.{i + 1}'] = d[f'wind.{i + 1}'] = r
        rest_w(at, d, m); res.append(moves.skeleton(at, d, move))
    return ts, res


REST = [math.atan2(-(b - a)[2], -(b - a)[1]) for a, b in zip(CAPE, CAPE[1:])]


def sides(r):
    """To the left and ahead along the floor, also for somebody who lies."""
    s = r @ X; s = unit(s * V(1, 0, 1)) if np.linalg.norm(s * V(1, 0, 1)) > .15 else unit(np.cross(Y, r @ Z) * V(1, 0, 1) + 1e-6); return s, np.cross(s, Y)


def hang(at, m, d):
    """The angles of the three parts of a cape: 0 is down, 90 degrees is backwards. It hangs, but not into the body."""
    side, ahead = sides(d['chest']); p = m['chest'][:3, 3] + d['chest'] @ (at['cape.1'] - at['chest']); angle = lambda v: math.atan2(-(v @ ahead), -v[1])
    hip = m['hips'][:3, 3] + d['hips'] @ V(0, .02, -.17); body = angle(d['chest'] @ -Y); leg = angle(sum(d[f'upperleg.{s}'] @ -Y for s in 'lr')); need = angle(hip - p)
    if body < -.9: return clear([max(body - .1, -1.6)] * 3, p, True)
    return clear([max(.10, need), max(.13, leg - .1 if leg > .8 else 0), max(.16, leg - .1 if leg > .8 else 0)], p, False)


def clear(angles, p, under):
    """Whatever would go into the floor lies on it."""
    out = []; y = p[1]
    for i, q in enumerate(angles):
        long = np.linalg.norm(CAPE[i + 1] - CAPE[i]); room = float(np.clip((y - .035) / long, -1, 1))
        if math.cos(q) > room: q = -math.acos(room) if under or q < -.6 else math.acos(room)
        out.append(q); y -= long * math.cos(q)
    return out


REACH = {'pawn': (1.3, .80), 'knight': (.99, .16), 'bishop': (.80, 1.06), 'rook': (1.0, .52), 'queen': (.85, .45), 'king': (1.19, .22)}
ROLE = ['pawn']
def rest_w(at, d, m):
    """Nothing in a hand goes through the floor."""
    r = d.get('handslot.r', d['hand.r']) @ axes('handslot.r'); p = m['handslot.r'][:3, 3]; a = r @ Y; up, low = REACH[ROLE[0]]; lo, hi = (.03 - p[1]) / up, (p[1] - .03) / low; y = np.clip(a[1], min(lo, .98), max(hi, -.98)) if lo < hi else 0.0
    # Whoever lies lets the weapon sink to the floor.
    y += (float(np.clip(lo, -.98, .98)) - y) * float(step(.62, .32, m['chest'][1, 3]))
    if abs(y - a[1]) < 1e-4: return
    flat = a * V(1, 0, 1); flat = unit(flat) if np.linalg.norm(flat) > 1e-3 else unit(d['hand.r'] @ -X * V(1, 0, 1) + 1e-6); b = flat * math.sqrt(max(1 - y * y, 0)) + Y * y; axis = np.cross(a, b); s = np.linalg.norm(axis)
    if s > 1e-6: d['handslot.r'] = turn(axis, math.atan2(s, a @ b)) @ d.get('handslot.r', d['hand.r'])


def behind(cape, parts, room=.026):
    """Moves a cape back wherever something on the back or a gown would come through it."""
    points = []
    for p in parts:
        if p is cape or p.group in ('Head', 'Crown'): continue
        w = p.weights(); arms = sum((k for n, k in w.items() if n.startswith(('upperarm', 'lowerarm', 'hand'))), np.zeros(len(p.v))); on = (arms < .5) & (p.v[:, 2] < 0); f = p.f[on[p.f[:, :3]].all(1)]; f = np.where(f < 0, f[:, :1], f); c = p.v[f]
        points.append(p.v[on]); points += [(c * k[:, None]).sum(1) for k in np.array([(1, 1, 1, 1), (3, 1, 1, 1), (1, 3, 1, 1), (1, 1, 3, 1), (1, 1, 1, 3), (1, 1, 0, 0), (0, 1, 1, 0), (0, 0, 1, 1), (1, 0, 0, 1)]) / np.array([4, 6, 6, 6, 6, 2, 2, 2, 2])[:, None]]
    q = np.concatenate(points); v = cape.v; g = .03; key = lambda a: np.round(a[:, :2] / g).astype(int); back = {}
    for (a, b), z in zip(key(q).tolist(), q[:, 2]): back[a, b] = min(back.get((a, b), 9), z)
    near = np.array([min(back.get((a + i, b + j), 9) for i in (-1, 0, 1) for j in (-1, 0, 1)) for a, b in key(v).tolist()]); room = room + .020 * bump(v[:, 1], 1.37, .16) + .034 * step(.75, .25, v[:, 1]); push = np.maximum(v[:, 2] - (near - room), 0) * (near < 5)
    # Soft hills instead of steps: every point goes at least as far as it must, and its neighbours come along.
    d2 = ((v[:, None, :2] - v[None, :, :2]) ** 2).sum(2); soft = (push[None] * np.exp(-d2 / (2 * .07 ** 2))).max(1); cape.v = v - Z * soft[:, None]


def figure(role, kit='cast'):
    """A figure of one set, its skeleton, all its points with their weights, and those that must stay above the floor."""
    import cast, importlib, paint
    kit = importlib.import_module(kit); paint.wear(kit); ROLE[0] = role; IDLE.clear(); IDLE.update(CALM | getattr(kit, 'IDLE', {})); b, parts = getattr(kit, role)(); f = cast.fit(b, role == 'queen')
    if kit is not cast:
        for p in parts:
            if p.name == 'Cape': behind(p, parts)
    at = dict(b.at)
    for s in 'lr': at[f'handslot.{s}'] = cast.slot(f, s)[1]
    vs = np.concatenate([p.v for p in parts]); w = {}; o = 0; hard = []; extra = []
    for p in parts:
        soft = p.w in (cast.skirt, cast.drape) or any(b.startswith('handslot') for b in p.weights()) or p.name == 'soft'; hard.append(np.full(len(p.v), not soft))
        for n, k in p.weights().items(): w.setdefault(n, np.zeros(len(vs)))[o:o + len(p.v)] = k
        o += len(p.v)
    if not any(k[n].any() for k in (p.weights() for p in parts) for n in k if n.startswith('foot')):
        # Nobody sees the feet below this gown, but they stand on the floor.
        for q in b.parts.values():
            k = q.weights(); feet = sum(x for n, x in k.items() if n.startswith(('foot', 'toes'))) if any(n.startswith('foot') for n in k) else np.zeros(len(q.v)); on = np.flatnonzero(feet > .5)
            if len(on): hard.append(np.ones(len(on), bool)); extra.append((q.v[on], {n: x[on] for n, x in k.items()}))
    for v, k in extra:
        for n in k: w.setdefault(n, np.zeros(len(vs)))
    solid_v = np.concatenate([vs] + [v for v, _ in extra]); solid_w = {n: np.concatenate([k] + [x.get(n, np.zeros(len(v))) for v, x in extra]) for n, k in w.items()}
    i = np.flatnonzero(np.concatenate(hard)); i = i[::9]; return at, parts, vs, w, (solid_v[i], {n: k[i] for n, k in solid_w.items() if k[i].any()})
