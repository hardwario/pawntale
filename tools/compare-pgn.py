# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Compares our PGN files with python-chess, a widely used chess library.

It plays random games with variations, comments, marks, arrows and clocks, lets Pawntale read and write them,
and checks that python-chess still finds exactly the same games.

    python3 -m venv /tmp/venv && /tmp/venv/bin/pip install chess
    /tmp/venv/bin/python tools/compare-pgn.py
"""
import io
import pathlib
import random
import re
import subprocess
import sys
import tempfile

import chess
import chess.pgn

random.seed(int(sys.argv[1]) if len(sys.argv) > 1 else 1)
WORDS = ["good", "Šach!", "(really)", "x < y", "50 %", "e4 is best", "\"quoted\"", "🙂"]


def grow(node, depth, clock):
    for _ in range(random.randint(1, 80 if depth == 0 else 6)):
        moves = list(node.board().legal_moves)
        if not moves:
            return
        chosen = random.sample(moves, min(len(moves), 2 if depth < 3 and random.random() < 0.1 else 1))
        children = [node.add_variation(m) for m in chosen]
        for child in children:
            if random.random() < 0.2:
                child.comments = [" ".join(random.sample(WORDS, random.randint(1, 4)))]
            if random.random() < 0.2:
                child.nags.add(random.randint(1, 20))
            if random.random() < 0.1:
                squares = [random.choice(chess.SQUARES) for _ in range(4)]
                child.set_arrows([(squares[0], squares[1]), (squares[2], squares[2])])
            if clock:
                child.set_clock(round(random.random() * 7300, 1))
                child.set_emt(round(random.random() * 100, 1))
        for child in children[1:]:
            grow(child, depth + 1, clock)
        node = children[0]


def make(i):
    game = chess.pgn.Game()
    if i % 4 == 1:
        game.setup(chess.Board.from_chess960_pos(random.randrange(960)))
    if i % 4 == 2:
        board = chess.Board()
        for _ in range(random.randint(1, 60)):
            if board.is_game_over():
                break
            board.push(random.choice(list(board.legal_moves)))
        board.clear_stack()
        game.setup(board)
    game.headers.update({"White": f"Žofie \"{i}\"", "Black": "back\\slash", "Date": "1999.??.??"})
    grow(game, 0, i % 2 == 0)
    end = game.end().board().outcome(claim_draw=False)
    game.headers["Result"] = end.result() if end else random.choice(["1-0", "0-1", "1/2-1/2", "*"])
    return game


def picture(node):
    """Everything about a move and what follows, in a form that can be compared."""
    clock = node.clock()
    emt = node.emt()
    text = " ".join(re.sub(r"\[%\w+ [^]]*\]", " ", " ".join(node.comments)).split())
    arrows = sorted(a.pgn() for a in node.arrows())
    own = node.move.uci() if node.move else node.board().fen()
    return (own, clock, emt, text, arrows, sorted(node.nags), [picture(c) for c in node.variations])


def difference(a, b):
    """The first move where two games are not the same."""
    if a[:-1] != b[:-1] or len(a[-1]) != len(b[-1]):
        return a[:-1], b[:-1], len(a[-1]), len(b[-1])
    return next((d for d in map(difference, a[-1], b[-1]) if d), None)


sys.setrecursionlimit(10000)
games = [make(i) for i in range(400)]
folder = pathlib.Path(tempfile.mkdtemp())
(folder / "in.pgn").write_text("\n\n".join(str(g) for g in games) + "\n", encoding="utf-8")
subprocess.run(["cargo", "run", "-q", "-p", "pawntale-core", "--example", "convert", folder / "in.pgn", folder / "out.pgn"], check=True)

out = open(folder / "out.pgn", encoding="utf-8")
for i, before in enumerate(games):
    after = chess.pgn.read_game(out)
    assert after and not after.errors, (i, after and after.errors)
    before = chess.pgn.read_game(io.StringIO(str(before)))
    a, b = picture(before), picture(after)
    if a != b:
        sys.exit(f"game {i} differs, see {folder}: {difference(a, b)}")
    for name in ["White", "Black", "Date", "Result", "FEN"]:
        same = before.headers.get(name) == after.headers.get(name)
        assert same, (i, name, before.headers.get(name), after.headers.get(name))
assert chess.pgn.read_game(out) is None
moves = sum(1 for g in games for _ in g.mainline())
print(f"{len(games)} games with {moves} moves in the main lines are the same")
