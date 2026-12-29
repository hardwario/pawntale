# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Reads glTF files with nothing but numpy."""
import json, struct, numpy as np, os
TYPES={5120:np.int8,5121:np.uint8,5122:np.int16,5123:np.uint16,5125:np.uint32,5126:np.float32}
SIZE={'SCALAR':1,'VEC2':2,'VEC3':3,'VEC4':4,'MAT4':16}
class Gltf:
    def __init__(s,path):
        d=open(path,'rb').read()
        if path.endswith('.glb'):
            n=struct.unpack('<I',d[12:16])[0]; s.j=json.loads(d[20:20+n]); s.bin=[d[28+n:]]
        else:
            s.j=json.loads(d); s.bin=[open(os.path.join(os.path.dirname(path),b['uri']),'rb').read() for b in s.j['buffers']]
        s.nodes=s.j['nodes']; s.par={c:i for i,x in enumerate(s.nodes) for c in x.get('children',[])}
        s.by={x.get('name',''):i for i,x in enumerate(s.nodes)}
    def get(s,i):
        a=s.j['accessors'][i]; v=s.j['bufferViews'][a['bufferView']]; t=np.dtype(TYPES[a['componentType']]); k=SIZE[a['type']]
        off=v.get('byteOffset',0)+a.get('byteOffset',0); st=v.get('byteStride',0) or t.itemsize*k
        raw=np.frombuffer(s.bin[v.get('buffer',0)],np.uint8)
        idx=off+np.arange(a['count'])[:,None]*st+np.arange(t.itemsize*k)[None]
        out=raw[idx].copy().view(t).reshape(a['count'],k)
        if a.get('normalized'): out=out/np.iinfo(t).max
        return out[:,0] if k==1 else out
    def anims(s): return [a['name'] for a in s.j.get('animations',[])]
