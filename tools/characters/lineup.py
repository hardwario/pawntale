# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""A picture of a whole set for the website and the README: three figures of White and three of Black, on a chessboard.

lineup.py <out folder> <set> [samples=96] [width=2000]"""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, math, numpy as np
from forge import *
import paint, moves, clips

args = sys.argv[sys.argv.index('--') + 1:]; folder, kit = args[:2]; opt = dict(a.split('=') for a in args[2:]); WIDTH = int(opt.get('width', 2000))
# The strongest stand in the middle, and everybody turns a little to the other side.
ROW = [('pawn', 'white', 20), ('knight', 'white', 34), ('queen', 'white', 12), ('king', 'black', -12), ('bishop', 'black', -14), ('rook', 'black', -20)]
GAP, BACK = 1.22, [.0, .3, .0, .0, .3, .0]
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
yup = lambda p: Vector((p[0], -p[2], p[1]))
for i, (role, side, angle) in enumerate(ROW):
    at, parts, vs, w, solid = clips.figure(role, {'knights': 'cast'}.get(kit, kit)); ob, v, _, _ = paint.blender(parts, role, side); ts, ms = clips.frames(role, 'Idle', at, solid)
    v = moves.bend(at, ms[0], vs, w) @ turn(Y, angle * RAD).T + V((i - 2.5) * GAP, 0, -BACK[i]); ob.data.vertices.foreach_set('co', np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1).astype(np.float32).ravel()); ob.data.update()


def aim(o, at, to): o.location = yup(at); o.rotation_euler = (yup(to) - yup(at)).to_track_quat('-Z', 'Y').to_euler(); sc.collection.objects.link(o)


def lamp(at, size, power, colour, to=(0, 1, 0)):
    l = bpy.data.lights.new('l', 'AREA'); l.size = size; l.energy = power; l.color = colour; aim(bpy.data.objects.new('l', l), at, to)


def plain(name, colour, rough):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value = (*colour, 1); b.inputs['Roughness'].default_value = rough; return m


# The board: two dark blues, and squares as wide as the room for one figure.
n = 40; me = bpy.data.meshes.new('board'); at = lambda i, k: ((i - n / 2) * GAP, (k - 8.5) * GAP, 0)
me.from_pydata([at(i, k) for k in range(n + 1) for i in range(n + 1)], [], [(k * (n + 1) + i, k * (n + 1) + i + 1, (k + 1) * (n + 1) + i + 1, (k + 1) * (n + 1) + i) for k in range(n) for i in range(n)])
[me.materials.append(plain(*x)) for x in (('dark', (.012, .020, .045), .30), ('light', (.050, .085, .160), .30))]; me.polygons.foreach_set('material_index', [(i + k) % 2 for k in range(n) for i in range(n)]); sc.collection.objects.link(bpy.data.objects.new('board', me))
# The night of the game (#14213A), with a warm light behind the two armies.
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; bg = w.node_tree.nodes['Background']; bg.inputs[0].default_value = (.0070, .0152, .0423, 1); bg.inputs[1].default_value = 1
lamp((-6.5, 4.2, 4.5), 2.2, 1150, (1, .92, .80)); lamp((6.5, 3.6, 4.0), 2.6, 620, (.86, .90, 1)); lamp((-4.5, 3.5, -4), 2, 900, (.50, .68, 1)); lamp((5, 3.5, -4), 2, 900, (1, .62, .40)); lamp((0, 3, 8), 5, 300, (1, 1, 1))
c = bpy.data.cameras.new('c'); c.lens = 85; o = bpy.data.objects.new('c', c); aim(o, (0, 1.6, 17.6), (0, 1.13, 0)); sc.camera = o
sc.render.engine = 'CYCLES'; pr = bpy.context.preferences.addons['cycles'].preferences; pr.compute_device_type = 'METAL'; pr.get_devices(); [setattr(d, 'use', d.type == 'METAL') for d in pr.devices]; sc.cycles.device = 'GPU'
sc.cycles.samples = int(opt.get('samples', 96)); sc.cycles.use_denoising = True; sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'
os.makedirs(folder, exist_ok=True); sc.render.resolution_x, sc.render.resolution_y = WIDTH, WIDTH * 36 // 100; sc.render.filepath = os.path.abspath(os.path.join(folder, kit + '.png')); bpy.ops.render.render(write_still=True)
