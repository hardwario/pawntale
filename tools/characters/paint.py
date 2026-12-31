# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Turns parts into Blender objects and gives them materials."""
import bpy, math, numpy as np, os
from forge import *

# Colours for the light and for the dark army.
SIDE = {
    'white': dict(steel=(.66, .69, .74), dark=(.30, .32, .36), trim=(.86, .56, .19), cloth=(.52, .47, .38), accent=(.012, .040, .175), leather=(.17, .085, .04),
                  mail=(.40, .42, .45), stone=(.50, .48, .44), fur=(.80, .77, .70), hair=(.23, .11, .05), wood=(.20, .10, .045), blade=(.75, .78, .82), pearl=(.85, .82, .76), skin=(1.0, 1.0, 1.0), lacquer=(.62, .59, .52), lace=(.014, .050, .21)),
    'black': dict(steel=(.040, .043, .052), dark=(.018, .018, .022), trim=(.70, .40, .13), cloth=(.022, .020, .025), accent=(.150, .006, .011), leather=(.035, .022, .018),
                  mail=(.060, .062, .070), stone=(.085, .088, .10), fur=(.075, .060, .052), hair=(.018, .013, .012), wood=(.045, .025, .015), blade=(.42, .44, .50), pearl=(.30, .02, .03), skin=(.86, .80, .78), lacquer=(.012, .011, .013), lace=(.19, .008, .012)),
}
FINISH = dict(steel=(.27, 1), dark=(.42, 1), trim=(.24, 1), cloth=(.88, 0), accent=(.80, 0), leather=(.55, 0), mail=(.42, 1), stone=(.78, 0), fur=(.95, 0), hair=(.60, 0),
              gem=(.1, 0), whitehair=(.6, 0), wood=(.55, 0), blade=(.16, 1), pearl=(.16, 0), skin=(.48, 0), lacquer=(.20, 0), lace=(.75, 0), void=(.9, 0), eye=(.10, 0))
TILE = {}
PLAIN = {side: dict(c) for side, c in SIDE.items()}, dict(FINISH)


def wear(kit):
    """Every set may have colours of its own: `SIDE` and `FINISH` in its file."""
    for side, c in PLAIN[0].items(): SIDE[side] = c | getattr(kit, 'SIDE', {}).get(side, {})
    FINISH.clear(); FINISH.update(PLAIN[1] | getattr(kit, 'FINISH', {}))


def tile(name):
    """Small pictures that repeat: rings of a mail shirt and threads of a cloth. The height is in the picture."""
    if name in TILE: return TILE[name]
    n = 128; y, x = np.mgrid[0:n, 0:n] / n
    if name == 'mail':
        # Four rings in one: every ring lies over two and under two others.
        h = np.zeros((n, n))
        for cx, cy, tilt in ((.25, .25, 1), (.75, .25, 1), (.25, .75, -1), (.75, .75, -1)):
            for ox in (-1, 0, 1):
                for oy in (-1, 0, 1):
                    dx, dy = x - cx - ox - (.0 if cy < .5 else .25), y - cy - oy; r = np.hypot(dx, dy * 1.05)
                    ring = np.clip(1 - np.abs(r - .235) / .075, 0, 1) ** .5 * (.62 + .38 * np.clip(tilt * dy / .25, -1, 1)); h = np.maximum(h, ring)
    elif name == 'weave':
        a, b = np.abs(np.sin(x * 8 * math.pi)), np.abs(np.sin(y * 8 * math.pi)); over = (np.floor(x * 8) + np.floor(y * 8)) % 2
        h = np.where(over > 0, a ** .6 * (.6 + .4 * b), b ** .6 * (.6 + .4 * a))
    elif name == 'lace':
        # Cords side by side, each braided of slanted threads.
        k = x * 4 % 1; side_ = np.abs(k - .5) * 2; h = np.sqrt(np.clip(1 - (side_ / .92) ** 2, 0, 1)) * (.55 + .45 * np.abs(np.sin((y * 4 + np.abs(k - .5) * 1.1) * math.pi * 2)) ** .7)
    img = bpy.data.images.new(name, n, n, float_buffer=True, is_data=True); px = np.ones((n, n, 4)); px[..., :3] = h[..., None]; img.pixels.foreach_set(px.astype(np.float32).ravel()); img.pack()
    TILE[name] = img
    return img


class Nodes:
    def __init__(s, name):
        s.m = bpy.data.materials.new(name); s.m.use_nodes = True; s.t = s.m.node_tree; s.t.nodes.clear()
    def add(s, kind, **k):
        n = s.t.nodes.new(kind)
        for a, b in k.items(): setattr(n, a, b)
        return n
    def link(s, a, b): s.t.links.new(a, b)
    def put(s, x, socket):
        if isinstance(x, (int, float)): socket.default_value = x
        elif isinstance(x, tuple): socket.default_value = x if len(x) == len(socket.default_value) else (*x, 1)[:len(socket.default_value)]
        else: s.link(x, socket)
    def math(s, op, a, b=0.0, c=None, clamp=False):
        n = s.add('ShaderNodeMath', operation=op, use_clamp=clamp); s.put(a, n.inputs[0]); s.put(b, n.inputs[1])
        if c is not None: s.put(c, n.inputs[2])
        return n.outputs[0]
    def mix(s, f, a, b, mode='MIX'):
        n = s.add('ShaderNodeMix', data_type='RGBA', blend_type=mode); s.put(f, n.inputs[0]); s.put(a, n.inputs[6]); s.put(b, n.inputs[7]); return n.outputs[2]
    def range(s, x, a, b, lo=0.0, hi=1.0):
        n = s.add('ShaderNodeMapRange', interpolation_type='SMOOTHSTEP')
        for v, i in ((x, 0), (a, 1), (b, 2), (lo, 3), (hi, 4)): s.put(v, n.inputs[i])
        return n.outputs[0]
    def rest(s): return s.add('ShaderNodeAttribute', attribute_name='rest').outputs['Vector']
    def noise(s, scale, detail=4, rough=.6, stretch=(1, 1, 1)):
        m = s.add('ShaderNodeVectorMath', operation='MULTIPLY'); s.link(s.rest(), m.inputs[0]); m.inputs[1].default_value = stretch
        n = s.add('ShaderNodeTexNoise'); s.link(m.outputs[0], n.inputs['Vector']); n.inputs['Scale'].default_value = scale; n.inputs['Detail'].default_value = detail; n.inputs['Roughness'].default_value = rough
        return n.outputs[0]
    def image(s, img, uv='src', scale=1.0, colour=False):
        u = s.add('ShaderNodeUVMap', uv_map=uv); v = u.outputs[0]
        if scale != 1.0:
            m = s.add('ShaderNodeVectorMath', operation='SCALE'); s.link(v, m.inputs[0]); m.inputs['Scale'].default_value = scale; v = m.outputs[0]
        n = s.add('ShaderNodeTexImage', image=img, interpolation='Cubic'); s.link(v, n.inputs[0]); return n.outputs[0]


def ao(n, far=.05, samples=8):
    a = n.add('ShaderNodeAmbientOcclusion', samples=samples); a.inputs['Distance'].default_value = far; return a.outputs['AO']


def worn(n, r=.005):
    """Edges where the paint has gone."""
    b = n.add('ShaderNodeBevel', samples=6); b.inputs['Radius'].default_value = r; g = n.add('ShaderNodeNewGeometry')
    d = n.add('ShaderNodeVectorMath', operation='DOT_PRODUCT'); n.link(b.outputs[0], d.inputs[0]); n.link(g.outputs['Normal'], d.inputs[1])
    e = n.range(d.outputs['Value'], .985, .86); return n.math('MULTIPLY', e, n.range(n.noise(38, 5), .35, .62))


GLOW = {'white': (.12, .45, 1.0), 'black': (1.0, .10, .04)}


def shade(kind, side, extra=None):
    """One material. It ends in a colour, a roughness, a metal value and a height, so that each can be drawn alone."""
    n = Nodes(f'{kind}'); c = SIDE[side].get(kind, (.01, .01, .012)); rough, metal = FINISH.get(kind, (.6, 0)); height = None; H = .0
    k = lambda f: tuple(min(1.0, x * f) for x in c)
    big, fine = n.noise(7, 5), n.noise(90, 6)
    if kind in ('steel', 'dark', 'blade', 'trim'):
        dirt = n.range(ao(n, .045), .95, .35); edge = worn(n); spots = n.range(n.noise(22, 8, .7), .55, .8)
        lift = {'white': 1.35, 'black': 4.2 if kind == 'steel' else 2.2}[side]
        if kind == 'trim': lift = 1.5
        col = n.mix(n.range(big, .3, .7), k(.86), k(1.1)); col = n.mix(edge, col, k(lift)); col = n.mix(n.math('MULTIPLY', dirt, .72), col, k(.24))
        scratch = n.noise(60, 3, .5, (1, .06, 1)); r = n.math('ADD', rough, n.math('MULTIPLY', n.range(big, .35, .7), .10)); r = n.math('ADD', r, n.math('MULTIPLY', spots, .14)); r = n.math('ADD', r, n.math('MULTIPLY', dirt, .3))
        height, H = n.math('ADD', n.math('MULTIPLY', scratch, .25), n.math('MULTIPLY', n.noise(26, 2), .8)), .0012
        rough = r
    elif kind == 'mail':
        t = n.image(tile('mail'), scale=1 / .030); dirt = n.range(ao(n, .06), .95, .3)
        col = n.mix(n.range(t, .05, .75), k(.10), k(1.25)); col = n.mix(n.math('MULTIPLY', dirt, .6), col, k(.2)); height, H = t, .004; rough = n.math('SUBTRACT', .66, n.math('MULTIPLY', t, .3)); metal = n.range(t, .1, .4)
    elif kind in ('cloth', 'accent'):
        t = n.image(tile('weave'), scale=1 / .022); dirt = n.range(ao(n, .07), .95, .3)
        col = n.mix(n.range(big, .3, .72), k(.78), k(1.14)); col = n.mix(n.math('MULTIPLY', n.range(fine, .3, .7), .30), col, k(.62)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, k(.22)); height, H = fine, .0010
        rough = n.math('ADD', rough, n.math('MULTIPLY', fine, .1))
    elif kind == 'lace':
        t = n.image(tile('lace'), scale=1 / .030); dirt = n.range(ao(n, .06), .95, .3)
        col = n.mix(n.range(t, .05, .8), k(.16), k(1.2)); col = n.mix(n.math('MULTIPLY', n.range(big, .35, .7), .3), col, k(.6)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, k(.15)); height, H = t, .004; rough = n.math('SUBTRACT', .80, n.math('MULTIPLY', t, .25))
    elif kind in ('panel', 'joint'):
        # Painted metal: a smooth coat that is worn at the edges, and dark parts below.
        dirt = n.range(ao(n, .04), .95, .35); edge = worn(n, .004); scuff = n.range(n.noise(40, 8, .75), .60, .74)
        col = n.mix(n.range(big, .3, .7), k(.92), k(1.05)); col = n.mix(n.math('MULTIPLY', scuff, .25), col, k(.6 if side == 'white' else 2.2)); col = n.mix(n.math('MULTIPLY', edge, .8), col, (.42, .43, .46) if side == 'white' else (.24, .25, .28)); col = n.mix(n.math('MULTIPLY', dirt, .75), col, k(.2))
        rough = n.math('ADD', n.math('ADD', rough, n.math('MULTIPLY', scuff, .18)), n.math('MULTIPLY', dirt, .3)); metal = n.math('MAXIMUM', metal, n.math('MULTIPLY', edge, .9)); height, H = n.noise(60, 3), .0003
    elif kind == 'lacquer':
        dirt = n.range(ao(n, .045), .95, .35); edge = worn(n, .004)
        col = n.mix(n.range(big, .3, .7), k(.88), k(1.08)); col = n.mix(n.math('MULTIPLY', edge, .7), col, k(1.6 if side == 'white' else 3.2)); col = n.mix(n.math('MULTIPLY', dirt, .75), col, k(.2))
        rough = n.math('ADD', n.math('ADD', rough, n.math('MULTIPLY', n.range(fine, .4, .7), .06)), n.math('MULTIPLY', dirt, .35)); height, H = n.noise(18, 2), .0010
    elif kind == 'leather':
        cr = n.noise(130, 6, .75); dirt = n.range(ao(n, .05), .95, .3); edge = worn(n)
        col = n.mix(n.range(big, .3, .7), k(.7), k(1.25)); col = n.mix(edge, col, k(2.4)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, k(.2)); height, H = cr, .0012; rough = n.math('ADD', .42, n.math('MULTIPLY', cr, .28))
    elif kind == 'stone':
        g = n.noise(48, 9, .78); dirt = n.range(ao(n, .05), .95, .3); edge = worn(n, .008)
        col = n.mix(g, k(.55), k(1.25)); col = n.mix(edge, col, k(1.7)); col = n.mix(n.math('MULTIPLY', dirt, .8), col, k(.16)); height, H = g, .005
    elif kind == 'fur':
        g = n.noise(110, 4, .6, (1, .18, 1)); dirt = n.range(ao(n, .06), .95, .3); col = n.mix(n.range(g, .3, .7), k(.45), k(1.15)); col = n.mix(n.math('MULTIPLY', dirt, .8), col, k(.15)); height, H = g, .008
    elif kind == 'wood':
        g = n.noise(46, 6, .6, (1, .08, 1)); dirt = n.range(ao(n, .05), .95, .3); col = n.mix(g, k(.5), k(1.35)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, k(.2)); height, H = g, .0015
    elif kind == 'hair':
        t = n.image(extra['colour']) if extra else None; dirt = n.range(ao(n, .04), .95, .3)
        col = n.mix(n.range(t, .05, .75), k(.25), k(1.7)) if t else n.mix(n.noise(160, 3, .6, (1, .1, 1)), k(.4), k(1.5)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, k(.15))
    elif kind == 'skin':
        t = n.image(extra['colour']); col = n.mix(1.0, t, c, 'MULTIPLY'); dirt = n.range(ao(n, .05), .95, .3); col = n.mix(n.math('MULTIPLY', dirt, .55), col, n.mix(1.0, t, (.22, .12, .10), 'MULTIPLY')); rough = n.math('ADD', n.math('MULTIPLY', n.image(extra['rough']), .8), .08)
    elif kind == 'whitehair':
        dirt = n.range(ao(n, .04), .95, .3); col = n.mix(n.range(n.noise(150, 3, .6, (1, .12, 1)), .3, .7), (.30, .29, .28), (.78, .77, .75)); col = n.mix(n.math('MULTIPLY', dirt, .7), col, (.10, .09, .09))
    elif kind == 'gem': col = GLOW[side]
    elif kind == 'eye': col = n.image(extra['colour'])
    elif kind.startswith('dyed'):
        # Clothes from the packs: light and dark stay, the colour is ours.
        t = n.image(extra['colour']); orm = n.image(extra['orm']); sep = n.add('ShaderNodeSeparateColor'); n.link(orm, sep.inputs[0])
        hsv = n.add('ShaderNodeSeparateColor', mode='HSV'); n.link(t, hsv.inputs[0]); hue, sat, val = hsv.outputs; P = SIDE[side]
        grey = n.range(sep.outputs[2], .35, .65); green = n.math('MULTIPLY', n.range(hue, .13, .20), n.math('SUBTRACT', 1.0, grey))
        lum = n.add('ShaderNodeRGBToBW'); n.link(t, lum.inputs[0]); L = n.range(lum.outputs[0], .0, .42)
        dye = lambda name, a, b: n.mix(L, tuple(min(1, x * a) for x in P[name]), tuple(min(1, x * b) for x in P[name]))
        col = n.mix(green, dye('leather', .35, 3.2), dye(extra.get('main', 'cloth'), .30, 1.5)); col = n.mix(grey, col, dye('steel', .3, 1.6)); dirt = n.range(ao(n, .05), .95, .3); col = n.mix(n.math('MULTIPLY', dirt, .6), col, (.004, .004, .005, 1))
        rough, metal = sep.outputs[1], sep.outputs[2]
    else: col = n.mix(0.0, k(1), k(1))
    if kind not in ('void', 'eye') and 'normal' in (extra or {}):
        nm = n.add('ShaderNodeNormalMap', uv_map='src'); n.link(n.image(extra['normal']), nm.inputs['Color']); normal = nm.outputs[0]
    elif height is not None:
        b = n.add('ShaderNodeBump'); b.inputs['Strength'].default_value = 1.0; b.inputs['Distance'].default_value = H; n.link(height, b.inputs['Height']); normal = b.outputs[0]
    else: normal = None
    p = n.add('ShaderNodeBsdfPrincipled'); n.put(col, p.inputs['Base Color']); n.put(rough, p.inputs['Roughness']); n.put(metal, p.inputs['Metallic'])
    if kind == 'gem': p.inputs['Emission Color'].default_value = (*GLOW[side], 1); p.inputs['Emission Strength'].default_value = 5
    if normal is not None: n.link(normal, p.inputs['Normal'])
    out = n.add('ShaderNodeOutputMaterial'); n.link(p.outputs[0], out.inputs[0])
    n.m['_'] = kind; n.out, n.bsdf, n.normal = out, p, normal; n.value = dict(colour=col, rough=rough, metal=metal)
    return n


def picture(name, data=False):
    i = bpy.data.images.load(os.path.join(SRC, name), check_existing=True)
    if data: i.colorspace_settings.name = 'Non-Color'
    return i


def extras(kind):
    b, o = 'base/', 'outfits/'
    if kind.startswith('skin:'):
        who = kind[5:]
        return dict(colour=picture(f'{b}T_Superhero_{who}_Dark{"" if who == "Male" else "_BaseColor"}.png'), rough=picture(f'{b}T_Superhero_{who}_Roughness.png', True), normal=picture(f'{b}T_Superhero_{who}_Normal.png', True))
    if kind.startswith('hand:'):
        who = kind[5:]
        return dict(colour=picture(f'{o}T_Regular_{who}_Dark_BaseColor.png'), rough=picture(f'{o}T_Regular_{who}_Roughness.png', True), normal=picture(f'{o}T_Regular_{who}_Normal.png', True))
    if kind.startswith('hair:'): return dict(colour=picture(f'{b}T_Hair_{kind[5]}_BaseColor.png'), normal=picture(f'{b}T_Hair_{kind[5]}_Normal.png', True))
    if kind.startswith('dyed:'):
        what, main = kind[5:].split('/'); return dict(colour=picture(f'{o}T_{what}_BaseColor.png'), orm=picture(f'{o}T_{what}_ORM.png', True), normal=picture(f'{o}T_{what}_Normal.png', True), main=main)
    if kind == 'eye': return dict(colour=picture(f'{b}T_Eye_Brown.png'))


def blender(parts, name, side, swap={}):
    """One Blender object with everything in it. Blender counts z upwards. `swap` gives a material another recipe."""
    v = np.concatenate([p.v for p in parts]); off = np.r_[0, np.cumsum([len(p.v) for p in parts])]
    f = np.concatenate([np.where(p.f >= 0, p.f + o, -1) for p, o in zip(parts, off)]); uv = np.concatenate([p.uv for p in parts])
    mat = np.concatenate([p.mat for p in parts]); own = np.repeat(np.arange(len(parts)), [len(p.f) for p in parts])
    me = bpy.data.meshes.new(name); me.from_pydata([(a, -c, b) for a, b, c in v], [], [[int(i) for i in q if i >= 0] for q in f])
    ob = bpy.data.objects.new(name, me); bpy.context.scene.collection.objects.link(ob)
    l = me.uv_layers.new(name='src'); l.data.foreach_set('uv', uv[f >= 0].astype(np.float32).ravel())
    kinds = sorted(set(mat)); made = {}
    for i, k in enumerate(kinds):
        n = shade({'hand': 'skin'}.get(k.split(':')[0], k.split(':')[0]), side, extras(k)); made[k] = n; me.materials.append(n.m)
    me.polygons.foreach_set('material_index', np.array([kinds.index(m) for m in mat]))
    at = me.attributes.new('rest', 'FLOAT_VECTOR', 'POINT'); at.data.foreach_set('vector', v.astype(np.float32).ravel())
    at = me.attributes.new('own', 'INT', 'FACE'); at.data.foreach_set('value', own.astype(np.int32))
    me.polygons.foreach_set('use_smooth', np.ones(len(f), bool)); me.update()
    # Edges sharper than the limit of a part stay sharp.
    import bmesh
    bm = bmesh.new(); bm.from_mesh(me); limit = np.array([p.smooth for p in parts]); bm.faces.ensure_lookup_table()
    for e in bm.edges:
        if len(e.link_faces) == 2 and e.calc_face_angle(0) > limit[own[e.link_faces[0].index]] * RAD: e.smooth = False
    bm.to_mesh(me); bm.free()
    w = {}
    for p, o in zip(parts, off):
        for b, k in p.weights().items():
            w.setdefault(b, np.zeros(len(v)))[o:o + len(p.v)] = k
    return ob, v, w, made
