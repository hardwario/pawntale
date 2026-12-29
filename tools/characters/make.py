# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes the file of one figure for the game. make.py <out folder> <figure> [size=2048] [small=1024] [triangles=30000]"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, bmesh, math, json, struct, subprocess, tempfile, time, numpy as np
from forge import *
import cast, paint, moves, clips

args = sys.argv[sys.argv.index('--') + 1:]; folder, role = args[:2]; opt = dict(a.split('=') for a in args[2:])
SIZE, SMALL, MOST = int(opt.get('size', 2048)), int(opt.get('small', 1024)), int(opt.get('triangles', 30000)); t0 = time.time()
say = lambda *a: print(f'[{role} {time.time() - t0:5.1f}]', *a, flush=True)
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
at, parts, V0, W, solid = clips.figure(role)

# ---------------------------------------------------------------- a place in the picture for everything

def turned(f, uv):
    """The places of a mirrored part: its faces were turned around, see `Part.flip`."""
    uv = uv[:, ::-1].copy(); t = f[:, 3] < 0; uv[t] = np.roll(uv[t], -1, axis=1); return uv


def roomy(p):
    """Faces need more room in the picture than the back of a cape."""
    kinds = set(p.mat); return 1.7 if any(str(k).startswith('skin') for k in kinds) else .55 if p.name == 'Cape' else 1.25 if p.group in ('Head', 'Crown') else .8 if p.w is cast.skirt else 1.0


def atlas(parts):
    own = [p for p in parts if p.twin is None or p.twin not in parts]; me = bpy.data.meshes.new('atlas'); off = np.r_[0, np.cumsum([len(p.v) for p in own])]
    me.from_pydata(np.concatenate([p.v for p in own]).tolist(), [], [[int(i) + o for i in q if i >= 0] for p, o in zip(own, off) for q in p.f]); ob = bpy.data.objects.new('atlas', me); sc.collection.objects.link(ob); bpy.context.view_layer.objects.active = ob; ob.select_set(True)
    f = np.concatenate([p.f for p in own]); l = me.uv_layers.new(name='UVMap'); l.data.foreach_set('uv', np.concatenate([p.uv for p in own])[f >= 0].astype(np.float32).ravel()); pick = np.concatenate([np.full(len(p.f), p.unwrap) for p in own])
    bpy.ops.object.mode_set(mode='EDIT'); bm = bmesh.from_edit_mesh(me); bm.faces.ensure_lookup_table()
    for q, y in zip(bm.faces, pick): q.select_set(bool(y))
    bmesh.update_edit_mesh(me)
    if pick.any(): bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=.002)
    bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale(); bpy.ops.object.mode_set(mode='OBJECT')
    l = me.uv_layers['UVMap']; uv = np.zeros(len(me.loops) * 2, np.float32); l.data.foreach_get('uv', uv); uv = uv.reshape(-1, 2); n = np.concatenate([np.full(int((p.f >= 0).sum()), roomy(p)) for p in own]); l.data.foreach_set('uv', (uv * n[:, None]).ravel())
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.pack_islands(margin=2.5 / SMALL, margin_method='FRACTION', rotate=True); bpy.ops.object.mode_set(mode='OBJECT')
    l.data.foreach_get('uv', uv.reshape(-1)) if False else None; flat = np.zeros(len(me.loops) * 2, np.float32); me.uv_layers['UVMap'].data.foreach_get('uv', flat); flat = flat.reshape(-1, 2); o = 0; area = 0
    for p in own:
        p.place = np.zeros((len(p.f), 4, 2)); k = int((p.f >= 0).sum()); p.place[p.f >= 0] = flat[o:o + k]; o += k
        a, b, c = p.place[:, 0], p.place[:, 1], p.place[:, 2]; d1, d2 = b - a, c - a; area += np.abs(d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]).sum() / 2 * (1 + (p.f[:, 3] >= 0).mean())
    bpy.data.objects.remove(ob)
    # The other side of the body uses the same place. It lies one picture further, so that it is drawn only once.
    for p in parts:
        if p.twin is not None and p.twin in parts: p.place = turned(p.twin.f, p.twin.place) + V(1, 0)
    say('atlas', len(own), 'of', len(parts), 'parts, filled', round(float(area), 2))


atlas(parts); place = np.concatenate([p.place for p in parts]); faces = np.concatenate([p.f for p in parts])

# ---------------------------------------------------------------- pictures

pr = bpy.context.preferences.addons['cycles'].preferences; pr.compute_device_type = 'METAL'; pr.get_devices(); [setattr(d, 'use', d.type == 'METAL') for d in pr.devices]
sc.render.engine = 'CYCLES'; sc.cycles.device = 'GPU'; sc.cycles.use_denoising = False; sc.view_settings.view_transform = 'Standard'; sc.render.bake.margin = 6; sc.render.bake.margin_type = 'EXTEND'; w = bpy.data.worlds.new('w'); sc.world = w; w.light_settings.distance = .30


def bake(ob, made, what, samples):
    img = bpy.data.images.new(what, SIZE, SIZE, float_buffer=True, is_data=True); sc.cycles.samples = samples
    for n in made.values():
        x = n.add('ShaderNodeTexImage', image=img); n.t.nodes.active = x; surface = n.out.inputs[0]
        for q in list(surface.links): n.t.links.remove(q)
        if what in ('colour', 'finish'):
            e = n.add('ShaderNodeEmission')
            if what == 'colour': n.put(n.value['colour'], e.inputs[0])
            else: c = n.add('ShaderNodeCombineColor'); c.inputs[0].default_value = 1; n.put(n.value['rough'], c.inputs[1]); n.put(n.value['metal'], c.inputs[2]); n.link(c.outputs[0], e.inputs[0])
            n.link(e.outputs[0], surface)
        else: n.link(n.bsdf.outputs[0], surface)
    bpy.context.view_layer.objects.active = ob; ob.select_set(True); kind = {'colour': 'EMIT', 'finish': 'EMIT', 'normal': 'NORMAL', 'shade': 'AO'}[what]; bpy.ops.object.bake(type=kind, use_clear=True)
    px = np.empty(SIZE * SIZE * 4, np.float32); img.pixels.foreach_get(px); bpy.data.images.remove(img); px = px.reshape(SIZE, SIZE, 4)[::-1, :, :3]; k = SIZE // SMALL
    if k > 1: px = px.reshape(SMALL, k, SMALL, k, 3).mean((1, 3))
    say(what); return px


def write(px, name, tmp, quality=None):
    """As WebP: soft pictures may lose a little, exact ones nothing."""
    raw = os.path.join(tmp, name + '.ppm'); d = np.clip(px * 255 + .5, 0, 255).astype(np.uint8); open(raw, 'wb').write(f'P6\n{d.shape[1]} {d.shape[0]}\n255\n'.encode() + d.tobytes()); out = os.path.join(tmp, name + '.webp')
    subprocess.run(['cwebp', '-quiet', '-m', '6', *(['-q', str(quality), '-sharp_yuv'] if quality else ['-near_lossless', '40']), raw, '-o', out], check=True); d = open(out, 'rb').read(); say(name, len(d) // 1000, 'kB'); return d


pictures = {}; tmp = tempfile.mkdtemp(); kept = os.path.join(SRC, 'pictures'); os.makedirs(kept, exist_ok=True); old = 'old' in opt
for side in ('white', 'black'):
    if old and side == 'black': break
    ob, v, _, made = paint.blender(parts, role, side); me = ob.data; l = me.uv_layers.new(name='atlas'); l.data.foreach_set('uv', place[faces >= 0].astype(np.float32).ravel()); me.uv_layers.active = l; l.active_render = True
    if old: keep = ob; pictures = {k: open(os.path.join(kept, f'{role}-{k}.webp'), 'rb').read() for k in ('white', 'black', 'normal', 'finish')}; break
    c = np.clip(bake(ob, made, 'colour', 24), 0, 1); pictures[side] = write(np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055), side, tmp, 92)
    if side == 'white':
        n = bake(ob, made, 'normal', 8); f = bake(ob, made, 'finish', 24); a = bake(ob, made, 'shade', 64)
        n = n * 2 - 1; n = n / np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-6); pictures['normal'] = write(n * .5 + .5, 'normal', tmp); f[..., 0] = a[..., 0]; pictures['finish'] = write(f, 'finish', tmp, 92)
        keep = ob; ob.hide_render = True; ob.select_set(False)
    else: bpy.data.objects.remove(ob)

for k, d in pictures.items(): open(os.path.join(kept, f'{role}-{k}.webp'), 'wb').write(d)

# ---------------------------------------------------------------- fewer triangles

ob = keep; me = ob.data
LIMB = {'head': 'Head', 'neck': 'Head'} | {f'{b}.{s}': n + {'l': 'Left', 'r': 'Right'}[s] for s in 'lr' for b, n in (('upperarm', 'Arm'), ('lowerarm', 'Arm'), ('hand', 'Arm'), ('handslot', 'Arm'), ('upperleg', 'Leg'), ('lowerleg', 'Leg'), ('foot', 'Leg'), ('toes', 'Leg'))}
GROUPS = ['Body', 'Head', 'ArmLeft', 'ArmRight', 'LegLeft', 'LegRight', 'Crown', 'Gem']


def group_of(p):
    """Which piece of the figure a face belongs to: the bone that carries most of it says it."""
    if p.group == 'Crown' and role == 'king': return np.full(len(p.f), 6)
    w = p.weights(); names = list(w); best = np.stack([w[b] for b in names]).argmax(0); g = np.array([GROUPS.index(LIMB.get(names[i], 'Body')) for i in best])[p.f[:, 0]]
    if p.w in (cast.skirt, cast.drape): g[:] = 0
    if role in clips.STAFF: g[np.isin(g, (4, 5))] = 0
    return np.where((p.mat == 'gem') & any(b.startswith('handslot') for b in w), 7, g)


g = np.concatenate([group_of(p) for p in parts]); a = me.attributes.new('piece', 'INT', 'FACE'); a.data.foreach_set('value', g.astype(np.int32))
for b, k in W.items():
    vg = ob.vertex_groups.new(name=b)
    for i in np.flatnonzero(k > .004): vg.add([int(i)], float(k[i]), 'REPLACE')
count = lambda: sum(len(p.vertices) - 2 for p in me.polygons); before = count()
# Curved and carved things can give more than plates.
fine = np.concatenate([np.full(len(p.v), 1.0 if p.unwrap or getattr(p, 'raw', False) else .35 if p.group in ('Head', 'Crown') else .6) for p in parts]); vg = ob.vertex_groups.new(name='fine'); [vg.add([int(i)], float(k), 'REPLACE') for i, k in enumerate(fine)]
bpy.context.view_layer.objects.active = ob; ob.select_set(True); me.uv_layers.remove(me.uv_layers['src'])
m = ob.modifiers.new('t', 'TRIANGULATE'); bpy.ops.object.modifier_apply(modifier='t')
if before > MOST: m = ob.modifiers.new('d', 'DECIMATE'); m.ratio = MOST / before; m.use_collapse_triangulate = True; m.vertex_group = 'fine'; m.vertex_group_factor = .5; bpy.ops.object.modifier_apply(modifier='d')
me = ob.data; ob.vertex_groups.remove(ob.vertex_groups['fine']); say('triangles', before, '->', len(me.polygons))
own = np.zeros(len(me.polygons), np.int32); me.attributes['own'].data.foreach_get('value', own); limit = np.array([p.smooth for p in parts]); bm = bmesh.new(); bm.from_mesh(me); bm.faces.ensure_lookup_table()
for e in bm.edges: e.smooth = not (len(e.link_faces) == 2 and e.calc_face_angle(0) > (limit[own[e.link_faces[0].index]] + 6) * RAD)
bm.to_mesh(me); bm.free(); me.uv_layers.active = me.uv_layers['atlas']; me.calc_tangents(uvmap='atlas')

# ---------------------------------------------------------------- the file

n = len(me.loops); get = lambda what, k, t=np.float32: (lambda a: (me.loops.foreach_get(what, a), a.reshape(n, k) if k > 1 else a)[1])(np.zeros(n * k, t))
vi, normal, tangent, sign = get('vertex_index', 1, np.int32), get('normal', 3), get('tangent', 3), get('bitangent_sign', 1); uv = np.zeros(n * 2, np.float32); me.uv_layers['atlas'].data.foreach_get('uv', uv); uv = uv.reshape(n, 2); co = np.zeros(len(me.vertices) * 3, np.float32); me.vertices.foreach_get('co', co); co = co.reshape(-1, 3)
back = lambda a: np.stack([a[:, 0], a[:, 2], -a[:, 1]], 1); co, normal, tangent = back(co), back(normal), back(tangent); uv[:, 1] = 1 - uv[:, 1]; uv[:, 0] %= 1.0 if (uv[:, 0] <= 2).all() else 1
BONE = list(ORDER); joints, weights = np.zeros((len(co), 4), np.uint8), np.zeros((len(co), 4), np.float32); names = [g_.name for g_ in ob.vertex_groups]
for i, x in enumerate(me.vertices):
    q = sorted(((y.weight, BONE.index(names[y.group])) for y in x.groups), reverse=True)[:4]; s = sum(a for a, _ in q) or 1
    for j, (a, b) in enumerate(q): joints[i, j], weights[i, j] = b, a / s
piece = np.zeros(len(me.polygons), np.int32); me.attributes['piece'].data.foreach_get('value', piece)

blob, views, accs = bytearray(), [], []


def store(a, kind, target=None, limits=False, norm=False):
    while len(blob) % 4: blob.append(0)
    views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': a.nbytes} | ({'target': target} if target else {})); blob.extend(a.tobytes()); code = {np.dtype(np.float32): 5126, np.dtype(np.uint16): 5123, np.dtype(np.uint32): 5125, np.dtype(np.uint8): 5121, np.dtype(np.int16): 5122}[a.dtype]
    accs.append({'bufferView': len(views) - 1, 'componentType': code, 'count': len(a), 'type': kind} | ({'min': np.atleast_1d(a.min(0)).tolist(), 'max': np.atleast_1d(a.max(0)).tolist()} if limits else {}) | ({'normalized': True} if norm else {})); return len(accs) - 1


def image(d):
    while len(blob) % 4: blob.append(0)
    views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': len(d)}); blob.extend(d); return {'bufferView': len(views) - 1, 'mimeType': 'image/webp'}


foot = {}


def shape(which, bone=None):
    """The triangles of one piece. With a bone, everything is stored as seen from it."""
    on = np.flatnonzero(piece == GROUPS.index(which))
    if not len(on): return None
    c = (on[:, None] * 3 + np.arange(3)).ravel(); i = vi[c]; p, nn, tt = co[i], normal[c], tangent[c]
    if bone: r = axes(bone); p, nn, tt = (p - at[bone].astype(np.float32)) @ r, nn @ r, tt @ r; foot[which] = V(0, p[:, 1].min(), 0) if which == 'Crown' else V(0, 0, 0) + p.mean(0); p = p - foot[which].astype(np.float32)
    key = np.concatenate([np.round(p, 5), np.round(nn, 2), np.round(uv[c], 5), np.sign(sign[c])[:, None]], 1).astype(np.float32); _, first, back_ = np.unique(key, axis=0, return_index=True, return_inverse=True); back_ = back_.reshape(-1); q = c[first]; F = np.float32
    a = {'POSITION': store(p[first].astype(F), 'VEC3', 34962, True), 'NORMAL': store(unit(nn[first]).astype(F), 'VEC3', 34962), 'TANGENT': store(np.concatenate([unit(tt[first]), np.sign(sign[q])[:, None]], 1).astype(F), 'VEC4', 34962), 'TEXCOORD_0': store(uv[q].astype(F), 'VEC2', 34962)}
    if not bone: a['JOINTS_0'] = store(joints[vi[q]], 'VEC4', 34962); w8 = np.round(weights[vi[q]] * 255); w8[:, 0] += 255 - w8.sum(1); a['WEIGHTS_0'] = store(w8.astype(np.uint8), 'VEC4', 34962, norm=True)
    t = np.uint16 if len(first) < 65536 else np.uint32; say(which, len(first), 'points', len(on), 'triangles'); return {'attributes': a, 'indices': store(back_.astype(t), 'SCALAR', 34963), 'material': 2 if which == 'Gem' else 0}


f32 = lambda a: [round(float(x), 6) for x in a]
Name = role.capitalize(); meshes, nodes = [], []
home = moves.skeleton(at, {b: np.eye(3) for b in ORDER}, V(0, 0, 0))
def local(m): return {b: (m[b] if b == 'root' else np.linalg.inv(m[PARENT[b]]) @ m[b]) for b in ORDER}
rest = local(home)
for b in ORDER: nodes.append({'name': b, 'translation': f32(rest[b][:3, 3]), 'rotation': f32(clips.q_of(rest[b][:3, :3]))})
for b, p in PARENT.items(): nodes[BONE.index(p)].setdefault('children', []).append(BONE.index(b))
inverse = np.stack([np.linalg.inv(home[b]).T for b in ORDER]).astype(np.float32); skin = {'joints': list(range(len(ORDER))), 'inverseBindMatrices': store(inverse, 'MAT4'), 'skeleton': 0, 'name': Name}; top = [0]
for which in GROUPS:
    hold = {'Crown': 'head', 'Gem': 'handslot.r'}.get(which); q = shape(which, hold)
    if q is None: continue
    meshes.append({'name': which if hold else f'{Name}_{which}', 'primitives': [q]}); nodes.append({'name': meshes[-1]['name'], 'mesh': len(meshes) - 1} | ({'translation': f32(foot[which])} if hold else {'skin': 0}))
    if hold: nodes[BONE.index(hold)].setdefault('children', []).append(len(nodes) - 1)
    else: top.append(len(nodes) - 1)

animations = []
for name in clips.plans(role):
    ts, ms = clips.frames(role, name, at, solid); chans, samps = [], []; times = store(ts.astype(np.float32), 'SCALAR', limits=True); ends = store(ts[[0, -1]].astype(np.float32), 'SCALAR', limits=True); L = [local(m) for m in ms]
    for i, b in enumerate(ORDER):
        if b == 'root' or b.startswith('wind'): continue
        q = np.array([clips.q_of(l[b][:3, :3]) for l in L])
        for j in range(1, len(q)):
            if q[j] @ q[j - 1] < 0: q[j] = -q[j]
        still = np.abs(q - q[0]).max() < 2e-4; samps.append({'input': ends if still else times, 'output': store(np.round((q[[0, -1]] if still else q) * 32767).astype(np.int16), 'VEC4', norm=True)}); chans.append({'sampler': len(samps) - 1, 'target': {'node': i, 'path': 'rotation'}})
        if b == 'hips': samps.append({'input': times, 'output': store(np.array([l[b][:3, 3] for l in L]).astype(np.float32), 'VEC3')}); chans.append({'sampler': len(samps) - 1, 'target': {'node': i, 'path': 'translation'}})
    animations.append({'name': name, 'channels': chans, 'samplers': samps})
say('movements', len(animations))

images = [image(pictures[k]) | {'name': k} for k in ('white', 'black', 'normal', 'finish')]
look_ = lambda name, i: {'name': name, 'doubleSided': True, 'pbrMetallicRoughness': {'baseColorTexture': {'index': i}, 'metallicRoughnessTexture': {'index': 3}}, 'normalTexture': {'index': 2}, 'occlusionTexture': {'index': 3}}
j = {'asset': {'version': '2.0', 'generator': 'Pawntale tools/characters'}, 'scene': 0, 'scenes': [{'nodes': [len(nodes)]}], 'nodes': nodes + [{'name': Name, 'children': top}], 'meshes': meshes, 'skins': [skin], 'animations': animations,
     'materials': [look_('White', 0), look_('Black', 1), {'name': 'Gem', 'pbrMetallicRoughness': {'roughnessFactor': .1, 'metallicFactor': 0}}], 'images': images, 'textures': [{'sampler': 0, 'source': i} for i in range(4)], 'samplers': [{'magFilter': 9729, 'minFilter': 9987, 'wrapS': 10497, 'wrapT': 10497}], 'accessors': accs, 'bufferViews': views}
while len(blob) % 4: blob.append(0)
j['buffers'] = [{'byteLength': len(blob)}]; text = json.dumps(j, separators=(',', ':')).encode(); text += b' ' * (-len(text) % 4)
os.makedirs(folder, exist_ok=True); out = os.path.join(folder, role + '.glb'); open(out, 'wb').write(struct.pack('<III', 0x46546C67, 2, 28 + len(text) + len(blob)) + struct.pack('<II', len(text), 0x4E4F534A) + text + struct.pack('<II', len(blob), 0x004E4942) + blob)
say('done', round(os.path.getsize(out) / 1e6, 2), 'MB')
