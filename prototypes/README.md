# Prototypes

Small programs that answer one question each. They are not the start of the real code and will not be kept working.

| Folder | Task | Question |
|---|---|---|
| `board` | T-009 | Can egui and a 3D board share one window and look like a game? |
| `board` | T-010 | Can pieces turn into characters and act out a capture? |
| `../packaging` | T-012 | Can we make one installable package for each system, with Stockfish inside? |
| `net` | T-011 | Can two computers find each other and play without a server of our own? |

Results are in [TRACKER.md](../docs/TRACKER.md), in the section "Prototype results".

## Board

```
cd board
cargo run
```

Click a piece, then a square. Drag with the right mouse button to turn and tilt the board. Promotion always gives a queen. Captures can be plain, short or full. Click or press space to skip a scene.

`cargo run -- --start "e2e4 d7d5"` starts from a position.

`cargo run -- --shots <folder>` plays a known game, checks that clicks hit the right squares in seven views, and saves a picture of each view.

`cargo run -- --film <folder> "e2e4 d7d5 e4d5"` saves every frame of the last move and checks that the board is right afterwards. `--short` films the short version, `--from-top` starts in 2D, `--interrupt space`, `back` or `select` disturbs the scene.

## Packages

The scripts have moved to [packaging](../packaging/README.md), where they build the real game.

## Network

On two computers in the same network:

```
cd net
cargo run -- nearby --name Ema                  # computer 1
cargo run -- nearby --name Jonas --invite Ema   # computer 2
```

Over the internet, the first player gets an invitation to send to the second one:

```
cargo run -- host --name Ema
cargo run -- join <invitation> --name Jonas
```

Type `e2e4` to move and `/hello` to chat. Add `--relay-only` on both sides to hide IP addresses from each other.

`./test.sh` runs every scenario on one computer.
