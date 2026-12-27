#!/usr/bin/env python3
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Copies a character file (.glb) and keeps only the animations we use.

    python3 slim.py <from.glb> <to.glb> <clip> [<clip> ...]      clips that a file does not have are ignored
"""
import json, struct, sys

source, target, keep = sys.argv[1], sys.argv[2], set(sys.argv[3:])
data = open(source, "rb").read()
size = struct.unpack("<I", data[12:16])[0]
doc, blob = json.loads(data[20 : 20 + size]), data[20 + size + 8 :]
doc["animations"] = [a for a in doc["animations"] if a["name"] in keep]

# Every place that points to an accessor.
users = [(p["attributes"], k) for m in doc["meshes"] for p in m["primitives"] for k in p["attributes"]]
users += [(p, "indices") for m in doc["meshes"] for p in m["primitives"] if "indices" in p]
users += [(s, "inverseBindMatrices") for s in doc.get("skins", [])]
users += [(s, k) for a in doc["animations"] for s in a["samplers"] for k in ("input", "output")]
old = sorted({d[k] for d, k in users})
for d, k in users:
    d[k] = old.index(d[k])
doc["accessors"] = [doc["accessors"][i] for i in old]
assert not any("sparse" in a for a in doc["accessors"])

# Then the same for the pieces of binary data behind them.
users = [(x, "bufferView") for x in doc["accessors"] + doc.get("images", []) if "bufferView" in x]
old = sorted({d[k] for d, k in users})
for d, k in users:
    d[k] = old.index(d[k])
views, out = [], b""
for i in old:
    view = doc["bufferViews"][i]
    start = view.get("byteOffset", 0)
    out += b"\0" * (-len(out) % 4)
    views.append({**view, "byteOffset": len(out)})
    out += blob[start : start + view["byteLength"]]
out += b"\0" * (-len(out) % 4)
doc["bufferViews"], doc["buffers"] = views, [{"byteLength": len(out)}]

text = json.dumps(doc, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
total = 12 + 8 + len(text) + 8 + len(out)
with open(target, "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, total))
    f.write(struct.pack("<I4s", len(text), b"JSON") + text)
    f.write(struct.pack("<I4s", len(out), b"BIN\0") + out)
print(f"{target.split('/')[-1]}: {len(data) // 1024} KB -> {total // 1024} KB, {len(doc['animations'])} clips")
