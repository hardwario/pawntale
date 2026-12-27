#!/usr/bin/env python3
# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Keeps the Intel half of Stockfish's Mac file working after signing.

The official file holds the neural network once, in the Apple half. The Intel half reads it from its own file at a fixed
position (see src/universal/nnue_embed.cpp in the Stockfish source). Signing moves the Apple half, so the position is wrong
afterwards and the engine quits on Intel Macs. Nothing else in Stockfish is changed.

  mac_engine.py sign <official file> <output> [identity]   sign, correct the position, sign again
  mac_engine.py check <official file> <signed file>        prove that the Intel half finds the network
"""
import hashlib, re, shutil, struct, subprocess, sys

INTEL, APPLE = 0x01000007, 0x0100000C


def halves(data):
    magic, count = struct.unpack_from(">II", data)
    assert magic == 0xCAFEBABE, "not a file for two processors"
    parts = (struct.unpack_from(">IIIII", data, 8 + 20 * i) for i in range(count))
    return {kind: (start, size) for kind, _, start, size, _ in parts}


def pointer(official):
    """Where the Intel half keeps the position, counted from its own start, and where the network is in the Apple half."""
    symbols = subprocess.run(["nm", "-arch", "x86_64", official], capture_output=True, text=True, check=True).stdout
    address = int(re.search(r"^([0-9a-f]+) \w _gUniversalNNUEOffset$", symbols, re.M)[1], 16)
    data = open(official, "rb").read()
    half = halves(data)
    inside = address - 0x100000000  # the usual start address of a 64-bit program
    position, size = struct.unpack_from("<QQ", data, half[INTEL][0] + inside)
    network = data[position : position + size]
    name = re.search(rb"nn-([0-9a-f]{12})\.nnue", data)[1].decode()
    assert hashlib.sha256(network).hexdigest().startswith(name), "the official file is not built the way we expect"
    return inside, position - half[APPLE][0], size, name


def check(official, signed):
    inside, _, size, name = pointer(official)
    data = open(signed, "rb").read()
    position, now = struct.unpack_from("<QQ", data, halves(data)[INTEL][0] + inside)
    good = now == size and hashlib.sha256(data[position : position + size]).hexdigest().startswith(name)
    print(f"Intel half {'finds' if good else 'DOES NOT FIND'} the network nn-{name}")
    return good


def sign(official, output, identity="-"):
    inside, network, _, _ = pointer(official)
    shutil.copyfile(official, output)
    shutil.copymode(official, output)
    # Apple wants a timestamp with a real certificate. Without a certificate ("-") there is none.
    timestamp = [] if identity == "-" else ["--timestamp"]
    command = ["codesign", "--force", "--options", "runtime", *timestamp, "-s", identity, output]
    subprocess.run(command, check=True, capture_output=True)
    with open(output, "r+b") as f:
        half = halves(f.read())
        f.seek(half[INTEL][0] + inside)
        f.write(struct.pack("<Q", half[APPLE][0] + network))
    subprocess.run(command, check=True, capture_output=True)
    return check(official, output)


if __name__ == "__main__":
    sys.exit(not {"sign": sign, "check": check}[sys.argv[1]](*sys.argv[2:]))
