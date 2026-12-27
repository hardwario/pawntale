# The Pawntale file format

A `.pawntale` file holds one game (D-035). It is a JSON text in UTF-8, so other programs can read it too.

```json
{
  "format": "pawntale",
  "version": 1,
  "pgn": "[Event \"?\"]\n…\n1. e4 {[%clk 0:09:58] [%emt 0:00:02] [%at 2026-12-24T17:42:12.300Z]} e5 *\n",
  "chat": [{ "at": "2026-12-24T17:42:30Z", "from": "white", "text": "Good luck" }],
  "replay": { "speed": "real", "view": "3d", "captures": "full", "theme": "night" }
}
```

| Field | Meaning |
|---|---|
| `format`, `version` | Always `pawntale` and `1`. A file with a higher version is refused with a clear message |
| `pgn` | The complete game in PGN, with variations, comments and times. Whoever only wants the game needs nothing else |
| `chat` | Optional. It is there only if the player chose to include it |
| `replay` | Optional, and so is every part of it. `speed` is `real` or seconds for each move, `view` is `2d` or `3d`, `captures` is `plain`, `short` or `full` |

Fields that a program does not know must be ignored. New optional fields do not change the version.

## Times in PGN

| Command | Meaning |
|---|---|
| `[%clk 0:09:58.4]` | What the player's clock showed after the move. Common in other programs |
| `[%emt 0:00:01.6]` | How long the move took. Common in other programs |
| `[%at 2026-12-24T17:42:12.300Z]` | When the move was played. Only Pawntale writes this, others skip it |

Three more things have no place in the PGN standard, so we use tags of our own: `PawntaleDelay` (seconds of delay for each move), `PawntaleEnding` (the exact reason why the game ended) and, as many programs do, `Variant "Chess960"`.
