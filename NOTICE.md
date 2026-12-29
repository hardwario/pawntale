# Copyright and licences

Copyright (C) 2026 HARDWARIO a.s.

People outside HARDWARIO who contribute to Pawntale keep the copyright to their work.

## Code

Pawntale is free software. You can redistribute it and change it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License or, at your option, any later version. It comes without any warranty. The full text is in [LICENSE](LICENSE).

## Artwork

Everything in the folder `assets` is under the [Creative Commons Attribution 4.0 International](assets/LICENSE) licence, unless a file next to it says otherwise. Please credit "Pawntale" with a link to this project.

## Name and logo

The name "Pawntale" and the Pawntale logo, including the app icon, are not covered by the licences above. You may use them to talk about Pawntale and to pass on unchanged copies. If you publish a changed version, please give it another name and another logo. This is a term under section 7(e) of the GNU General Public License.

## HARDWARIO

Pawntale is a project of [HARDWARIO a.s.](https://www.hardwario.com/) The name and the logo of HARDWARIO are trademarks, and none of the licences above covers them. You may pass on the files in `assets/sponsor` unchanged, as a part of Pawntale ([terms](assets/sponsor/LICENSE.txt)). If you publish a changed version, please delete that folder and its line in `crates/pawntale-app/Cargo.toml`, and run `packaging/installer/make.py`, which makes the pictures of the Windows installer without the logo. The game then no longer mentions HARDWARIO. This too is a term under section 7(e) of the GNU General Public License.

## Work of others

| What | Where | Author | Licence |
|---|---|---|---|
| Bodies, clothes and movements of the characters | `assets/characters` | Quaternius | [CC0](assets/characters/LICENSE-quaternius.txt) |
| A few movements and weapons from "Adventurers" | `assets/characters` | Kay Lousberg | [CC0](assets/characters/LICENSE-adventurers.txt) |
| Recordings that our sounds are mixed from | `assets/sounds` | [All of them](assets/sounds/SOURCES.txt) | CC0 or public domain |
| Orchestra (VSCO 2 CE, VCSL) | `assets/sounds`, `assets/music` | Versilian Studios and others | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |
| Font Bricolage Grotesque | `assets/fonts` | The Bricolage Grotesque Project Authors | [OFL 1.1](assets/fonts/Bricolage-OFL.txt) |
| Font Figtree | `assets/fonts` | The Figtree Project Authors | [OFL 1.1](assets/fonts/Figtree-OFL.txt) |
| Opening names | `crates/pawntale-core/data/openings` | [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) |

The folder `prototypes` has copies of older characters and of the fonts.

Installation packages also contain:

- [Stockfish](https://stockfishchess.org), a separate program under the GNU General Public License, version 3, with its source code. On macOS, `packaging/mac_engine.py` signs it with our certificate and corrects one address inside, which moves because of that. Nothing else is changed.
- About 700 Rust libraries, built into our program. `cargo deny check` makes sure that their licences fit ours, and `packaging/licences.py` puts their texts into the file `LIBRARIES.txt` in every package.

Windows, macOS, Linux, GitHub and all other names belong to their owners. They have nothing to do with Pawntale and do not support it.
