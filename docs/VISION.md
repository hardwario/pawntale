# Pawntale: vision

Status: approved by the owner on 2026-12-25. Decision numbers (D-…) refer to [TRACKER.md](TRACKER.md).

Pawntale was called Ferromate until 2026-12-25. A quick trademark search found no conflict (T-008).

## In one sentence

Pawntale is a free, open-source chess game for the desktop that a child can start in seconds, that a club player can take seriously, and that connects two people directly, without accounts or a game server.

## What success means

A great open-source game with a good reputation (D-033). It is free, and it does not have to earn anything.

## Who it is for

| Player | What they need |
|---|---|
| Family at one computer | Start a game in two clicks, the board can turn to whoever is on move, captures are fun to watch |
| Two friends in the same room or office | See each other in a list and start playing, with no codes or IP addresses |
| Two friends far apart | Send one link, play, chat |
| Child playing alone | An opponent that can be beaten, and hints |
| Club or tournament player | Proper clocks, standard notation, PGN, keyboard input, analysis, no visual noise |

If their needs conflict, the first screen serves families and friends. Professional tools are one step away (D-014).

## Principles

1. **Easy first, depth on demand.** Defaults work without reading anything. Advanced options sit in one place.
2. **Your games are yours.** Games are stored locally and can always be exported as PGN. No account, no tracking.
3. **Direct between players.** Moves and chat go peer to peer and encrypted.
4. **The rules are always right.** Effects, views and network never change what is legal or how the game is recorded.
5. **Open for good.** The game and every change to it stay open source.

## Playing

### On one computer
- The board turns to the player on move, half a second after the move has finished (D-039). It turns around its centre, which stays in place (D-043). The next player's clock starts when the board has turned (D-041). Turning is off until somebody switches it on, because many people find it restless (D-073).
- The player to move is easy to see: a gold outline around the name, a label such as "White to move", and a gold clock (D-045).
- Optional clock, undo by agreement, pause.

### On the local network
- Open "Play nearby", see the other players by name, invite, accept, play.
- Must work with no internet connection at all.

### Over the internet
- Create an invitation and send it as a link, a QR code or a text code.
- People you have played with are remembered, so the next game needs no new link.
- If the connection drops, the game waits and continues when both sides are back.
- Both players must be online at the same time, because there is no server to hold the moves.
- Only invited or nearby players. No public lobby, no accounts (D-017).

### Against the computer (D-015)
- Beginner levels use our own very simple player, because Stockfish's adjustable rating starts at 1320.
- Stronger levels, hints and analysis use Stockfish.
- Ten levels: the first five are our own player, the others are Stockfish.

## Chess features

**In the first public version**
- All rules: castling, en passant, promotion, check, checkmate, stalemate, insufficient material, threefold and fivefold repetition, 50-move and 75-move rules
- Resign, draw offer, takeback request, rematch with colours swapped
- Clocks: no limit, sudden death, increment, delay, with presets and custom values
- Input by drag, by click and by keyboard. Legal moves can be shown or hidden
- Move list with timestamps, captured pieces, material balance
- English and Czech, prepared for more languages (D-031)

**For serious players**
- PGN and FEN import and export, position editor
- Replay with variations and comments, arrows and square highlights
- Analysis with Stockfish or another UCI engine
- Opening names, game library with search
- Premoves (off until somebody switches them on, D-076), Chess960

**Later ideas:** spectators, puzzles, lessons for children, tournament mode, electronic boards.

## Moves, notation and replay

- The move list is a **panel that can be collapsed**. It shows both notations side by side (D-020):

  | | White | | Black | |
  |---|---|---|---|---|
  | 1. | ♙ E2 → E4 | `e4` | ♟ E7 → E5 | `e5` |
  | 2. | ♘ G1 → F3 | `Nf3` | ♞ B8 → C6 | `Nc6` |

- Every move stores when it was played, how long it took and what the clock showed.
- Games can be saved in two formats (D-022):
  - **PGN** opens in other chess programs. Our timestamps go into comments, which other programs should skip.
  - **Pawntale's own format** is one file with the complete PGN inside, plus optional chat, replay settings and theme (D-035).
- Replay runs at real speed, at a fixed speed or step by step, in 2D, in 3D or with the scenes.
- Chat is not part of a shared game unless the player chooses to include it.

## The board

- **One board, one camera.** The 2D view is the camera looking straight down. Tilting it leads smoothly into 3D.
- The top view uses flat symbols, which fade into 3D pieces as the camera tilts (D-018). 3D pieces are hard to tell apart from above.
- Piece sets, board themes, high contrast, and colours that work for colour-blind players.

## Scenes for captures

- On a capture, both pieces turn into characters. The attacker walks up and strikes, the defender falls, and the winner turns back into a chess piece.
- Tone: adventurous and a bit funny, with no blood anywhere (D-071).
- **Scope control:** six attackers and five possible victims (a king is never captured) make 30 pairs. We started with one attack per attacker and one defeat per victim, 11 animations in total, and the cinema added the other endings.
- Checkmate gets its own finale.
- There are five sets of characters: knights, samurai, vikings, robots and Greek legends (D-075). Everybody chooses their own, and the scenes are the same for all, because the weapons of a role have the same reach in every set. The robots have no voices.
- Both sides have the same characters. Light clothes mean White, dark clothes mean Black (D-042). They are made for players from about nine years on, so they look like people and not like toys (D-067).
- Every character wears its own piece, so that children learn who is who: the horse of the knight, the mitre of the bishop, the battlements of the rook. Each of the six also has a colour and effects of its own.
- **Three choices (D-071).** *Plain chess* has no characters and no effects. *Quick scenes* take about 2 seconds with a still camera. *Cinema mode* is the default for everybody: films of 4 to 6.5 seconds with slow motion and black bars. The camera stays far enough to see the battlefield.
- In cinema mode there are seven endings: thrown to the stars, armour in pieces, turned to stone, struck by lightning, frozen and shattered, carried off by a whirlwind, or taken by a hand from below. Every attacker knows two of them.
- The game asks at the first start how captures should look, and shows a preview next to the choices (D-072). The same page opens from the settings.
- The characters have quiet voices without words: a short "hup" before a blow, and a surprised "oh" from the one who loses (D-074). Nobody screams. The voices have a switch of their own.
- No player loses time to an animation: the next clock starts when it is over (D-057). It can be skipped and is off by default in fast games (D-028).

## Chat

- Available in network games, to the opponent only.
- Free text, ready-made phrases and emoji, with mute and block.
- A child profile allows ready-made phrases and emoji only (D-027), and always plays through a relay on the internet (D-038).

## Technical direction

### Main parts
- **Interface:** egui, inside the **Bevy** game engine, which draws the 3D scene (D-013). egui looks like a developer tool by default, so our own theme, fonts and icons are planned as real work.
- **Rules:** `shakmaty`, with `pgn-reader` for PGN (D-021).
- **Strong play and analysis:** Stockfish, shipped with the app and run as a separate program (D-015).
- **Network:** iroh for both the internet and the local network, so there is one protocol to build and test.

### Structure

| Crate | Responsibility | Knows about graphics |
|---|---|---|
| `pawntale-core` | Game state, clocks, notation, files | No |
| `pawntale-net` | Discovery, invitations, game and chat protocol over iroh | No |
| `pawntale-engine` | Beginner player, control of Stockfish and other UCI engines | No |
| `pawntale-app` | Window, board, interface, effects, sound | Yes |

### Network rules
- Each installation has its own key, which is its identity. The opponent cannot be impersonated.
- Both sides check every move by the rules. An illegal move from the other side is rejected.
- Each side measures its own thinking time, so network delay costs nobody time. The other side checks that the numbers are plausible (D-026).
- Cheating with an engine cannot be prevented between two private computers. We say so and do not pretend otherwise.

## Licence and business

- **Code:** GPL-3.0 or later for everything (D-034, D-036). Anyone may use, change and sell it, but whoever distributes a version must also provide its source code.
- **Artwork:** our own characters and animations under CC BY 4.0. **Name and logo:** reserved (D-024).
- **Owner:** HARDWARIO a.s. holds the copyright and the name (D-052). It hosts the repository, signs the releases, owns the domain (D-048) and runs the relay (D-029). The first screen names it as the maker (D-064).
- **Contributors** keep their copyright. They sign off their commits (D-025).
- **Channels:** GitHub and the website. There will be no version on Steam (D-065).
- **What this gives up:** Apple's App Store, including iPad, is doubtful with GPL code. Going back would mean replacing the GPL parts and getting the agreement of every contributor.

## Main risks

| Risk | What we do about it |
|---|---|
| Character models and animations cost more than the code | Start with 11 animations, use CC0 packs first, commission later |
| egui looks unfinished to families | Design and theme prototype before building all screens |
| Bevy releases often break code, and `bevy_egui` must catch up first | Upgrade on purpose, not automatically. Keep rules, network and engine independent of Bevy |
| Some networks block direct connections | iroh falls back to relays. HARDWARIO runs one for Pawntale, and the game uses no other server (D-061). If it is down, there are no new games over the internet |
| Peer-to-peer play shows each player's IP address to the other | The child profile always plays through a relay, which hides the address. Everyone else can switch this on, and we say clearly what it does (D-038) |
| Windows and macOS warn about apps from unknown makers, which scares families away | HARDWARIO signs the releases with the accounts it already has (D-046, T-029) |
| The name conflicts with a trademark | Quick search is clean (T-008). Get a professional check before spending money on the name |

## Not planned

Accounts, rankings, public matchmaking, advertising (apart from the one line that names the maker, D-064), tracking, a browser version, iPad. Each can be reconsidered later.

## Facts checked on 2026-12-25

| Topic | Finding |
|---|---|
| iroh | 1.7.0, MIT or Apache-2.0. Local discovery is a separate crate, `iroh-mdns-address-lookup` 0.6.1, and works without internet |
| iroh public relays | Free, rate-limited, no uptime guarantee. Their documentation advises against production use |
| iroh relay-only mode | Works in 1.7.0 when both sides switch off direct connections (tested in our prototype) |
| Bevy | 0.20.1, MIT or Apache-2.0. Examples cover animated glTF, blending and animation events |
| `bevy_egui` | 0.43.2, MIT, works with Bevy 0.20. Uses egui 0.36, while the latest egui is 0.38 |
| `shakmaty`, `pgn-reader` | 0.31.0 and 0.30.0, GPL-3.0 or later, updated in December 2026 |
| Stockfish | Version 19, GPL-3.0, about 100 MB for each system. Its `UCI_Elo` setting goes from 1320 to 3190. We have not tested how its weakest settings feel to a beginner |
| Sounds | CC0 recordings: the film archive of the USC on archive.org, FSD50K (Freesound), and the orchestras VSCO 2 CE and VCSL. Some large sites do not allow programs to fetch their files, and we took nothing from them |
| Animated characters | CC0 packs exist (Quaternius, KayKit). Bodies and movements of Quaternius are the base of our characters, KayKit's were used up to version 1.2.0 |
| Name | `pawntale` is free on crates.io and GitHub. The .com, .app and .org domains are unregistered. No game or app with this name came up on Steam, in the App Store or in a web search. In the US trademark register the only similar entry is PAWNTAILS, an abandoned application for pet toys. TMview, which covers the EU and national offices, shows no result. This is not a legal check |

The licensing notes are our reading, not legal advice.
