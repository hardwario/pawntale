# Pawntale: tracker

Last update: 2027-01-01. The vision is in [VISION.md](VISION.md).

**How it works**
- Tasks are `T-001…`, decisions are `D-001…`. A number is never reused or changed.
- An item moves between sections. It is not copied or deleted. Dropped items go to Done with the note "dropped" and the reason.
- A decision is done only when the project owner makes it. Recommendations are only proposals.
- A changed decision gets a new number, and the old one says what replaced it.

**Current phase:** M6, release 1.0. The owner asked on 2026-12-26 to build everything up to M6 in one go, so M2 to M5 are finished except for the tests that one Mac does not allow (see Tasks ongoing). Pawntale is a project of HARDWARIO a.s. (D-048, D-052)

## Milestones

| | Goal | Result |
|---|---|---|
| M0 | Vision | Vision approved, name secured, main screens sketched |
| M1 | Prove the risky parts | Four small prototypes: 3D with egui, a dramatic capture, a network game, packages for three systems |
| M2 | Local game, v0.1 | Complete chess for two on one computer, in 2D and 3D, saved and replayed |
| M3 | Network game, v0.2 | Local network and internet play with chat |
| M4 | Serious player, v0.3 | Computer opponent, analysis, library, editor |
| M5 | Dramatic mode, v0.4 | 11 animations and the checkmate finale |
| M6 | Release 1.0 | Signed installers, accessibility |
| M7 | More to play with | More piece sets. There will be no version on Steam (D-065) |

## Tasks ongoing

| No. | Task | Milestone | Note |
|---|---|---|---|
| T-038 | Secure the name Pawntale: GitHub, crates.io, domains | M0 | GitHub is done: `hardwario/pawntale` (D-048). The owner bought `pawntale.org` on 2026-12-27, and it is in the Cloudflare account of HARDWARIO, with our website (T-059). The relay has its name there, too (T-030). crates.io is optional, because we publish no library |
| T-011 | Prototype: two computers find each other on a network without internet, then connect over the internet. Check whether discovery can carry a player name | M1 | Works on one Mac, and between two separate Linux systems in containers. On 2026-12-27 the owner played on a Mac against a person on a real computer with Linux Mint, on the same network. Still to test: two different networks, which the owner plans for 2026-12-28. Nobody can test Windows against another computer at the moment |
| T-021 | Play nearby (local network) | M3 | Finding each other, inviting, playing, rematch and lost connection work between two copies on one Mac. Between two Linux systems, a whole evening works, also without internet and with a VPN. A Mac and a computer with Linux Mint played a real game at the owner's home on 2026-12-27. Still to test: Windows (T-011) |
| T-022 | Play over the internet: link, QR code, remembered players | M3 | Works between two copies on one Mac, directly and through a relay. Still to test: two different networks (T-011) |
| T-073 | Better 3D graphics: characters with more detail, an effect for every role, and light that shows what things are made of. Asked for by the owner on 2026-12-28 | M5 | Works. The characters of this version are replaced by T-076. The effects are made in code (`effects.rs`) and the room with lamps that is reflected in gold, steel and the pieces (`light.rs`), so there are no new files and no licences. The squares keep the colours of their themes. On the owner's Mac, a picture takes about 5 % longer (4.7 ms instead of 4.5 at 2560 × 1600), and the start 0.3 seconds, hidden behind the first picture. Without a graphics card, the game leaves out the reflections: they made it 23 % slower than 1.1.1 there, and now it is 5 %. The owner approved the characters on 2026-12-28 and still has to look at the light. The README and the Windows installer have new pictures. The films of the website and `docs/images/social-preview.png` (made by `tools/social-preview.py`) show the new characters, too. On GitHub, the owner has to upload the second one by hand |
| T-074 | The cinema: long and cruel captures with blood, for adults who switch it on (D-066). Asked for by the owner on 2026-12-28 | M5 | **Without blood since T-082.** Works. On 2026-12-28 the owner wanted the scenes 30 % shorter and the camera further away, and both are done. Six fates (`drama/cinema.rs`): pierced, cut to pieces, beheaded, struck by lightning, frozen and shattered, taken to hell. Every attacker knows two, and the squares decide which one comes, so a replay looks the same. At checkmate, the king goes to hell. No scene may take longer than 8 seconds, because both copies of a network game wait that long for the clocks (`LONGEST_SCENE`), and a test checks it. Not more than three flashes in a second, because more of them can cause seizures. Tested by the script `tests/ui/cinema.txt` and by filming all six on macOS. The website has a section with three films, and the README a picture: storm, ice and hell, because the owner wants no blood there. The owner approved the films of the scenes on 2026-12-28. Not tried on Windows and Linux yet |
| T-082 | No blood anywhere, new endings, voices, and a question at the first start (D-071 to D-074). Asked for by the owner on 2026-12-31, after people had found the blood wrong for young players | M7 | Works, published in 1.4.0 (T-084). Seven endings (`drama/cinema.rs`): the stars, armour in pieces, stone, storm, ice, whirlwind, and the hand from below. Everything that showed wounds is deleted, also the sprites and the sounds. The preview (`preview.rs`) plays a short game in which every move captures and every role attacks once, on the real board. 25 new recordings (`assets/sounds`), 12 of them voices of a man and a woman, played higher or deeper for each role. The first voices came from old films, with shouts, screams and laughs. The owner found them silly and intimidating, so they were replaced. Settings of older versions are renewed once: the short scenes become cinema mode, and the board does not turn any more. The owner listened to the new voices on the same day and chose them over a version without any. Not tried on Windows and Linux yet |
| T-083 | Four more sets of characters: samurai, vikings, robots and Greek legends (D-075). Asked for by the owner on 2026-12-31 | M7 | Works, published in 1.5.0 (T-085). 24 new figures, made in code like the knights (`tools/characters`): the same bones, movements and weapon lengths in every set, so the scenes did not change. Everybody wears their chess piece (D-067), and light clothes still mean White (D-042). The set is chosen on the page of the first question and in the settings, and the preview shows it at once. The game loads only the chosen set (`recast` in `drama.rs`), so four more sets cost no memory, but the downloads grow by about 40 MB. The robots have no voices, because the recordings are of people. Tested by the script `tests/ui/sets.txt` and by filming scenes of every set on macOS. The website has a section with all five sets, and the README a picture. The owner approved the characters on 2026-12-31. The tests on GitHub show every set on Linux, without a graphics card. Nobody has looked at them on a real computer with Windows or Linux yet |
| T-086 | Planned moves are off (D-076), and the marks in the list of moves have room. Asked for by the owner on 2026-12-31 | M7 | Works, published in 1.5.1 (T-087). The setting has a new name in the file (`plan_moves`), so it is off for everybody once. In a list with times, the columns stand closer together, and the time goes below a move that is too long. A test draws the longest moves with every mark in five widths and looks for texts that touch each other |

## Tasks ahead

| No. | Task | Milestone | Depends on |
|---|---|---|---|
| T-043 | More piece sets. The vision promises them, and there is only one so far | M7 | T-040 |
| T-071 | Tell people about the game: Rust, Bevy and chess communities, and the channels of HARDWARIO. The owner wants to do it in January 2027 | M7 | T-022 |
| T-072 | A second server, so that a failure of the first one does not stop games over the internet. Only if many people play | M7 | T-071 |

## Tasks done

| No. | Task | Date |
|---|---|---|
| T-001 | Capture the original brief as decisions D-001 to D-012 | 2026-12-25 |
| T-002 | Check versions and licences of candidate libraries | 2026-12-25 |
| T-003 | First check of the name Ferromate (without trademarks) | 2026-12-25 |
| T-004 | Compare egui inside Bevy with egui and our own renderer | 2026-12-25 |
| T-005 | Write the first draft of the vision and this tracker | 2026-12-25 |
| T-006 | Review the vision with the owner in an interview and make the open decisions | 2026-12-25 |
| T-036 | Find an alternative name and check its availability (without trademarks) | 2026-12-25 |
| T-032 | Owner approves vision draft 2 | 2026-12-25 |
| T-007 | Sketch the main screens. Five screens approved by the owner | 2026-12-25 |
| T-008 | Quick trademark search for Pawntale: no live conflict in the US register, no result in TMview ("contains pawntale"). Not a legal check | 2026-12-25 |
| T-009 | Prototype: board with egui panels, smooth change from 2D to 3D, theme that does not look like a developer tool. Tried by the owner, whose changes are D-039 to D-041 | 2026-12-25 |
| T-041 | Find out who plays Black in dramatic mode. Decided by the owner: the same characters as White (D-042) | 2026-12-25 |
| T-010 | Prototype: dramatic captures with CC0 characters, for all pieces, in a full and a short version. Tried by the owner, whose changes are D-042 to D-045 | 2026-12-25 |
| T-033 | Rename the project folder from `ferromate` to `pawntale`. Done before T-038, as the owner asked | 2026-12-26 |
| T-014 | Game state and all draw rules on top of `shakmaty` | 2026-12-26 |
| T-015 | Clocks: sudden death, increment, delay | 2026-12-26 |
| T-016 | Both notations and PGN with timestamps. Compared with python-chess in both directions (`tools/compare-pgn.py`) | 2026-12-26 |
| T-035 | Pawntale's own game format, described in [FILE-FORMAT.md](FILE-FORMAT.md) | 2026-12-26 |
| T-017 | Board and input: drag, click, keyboard, typed moves, premoves, promotion, highlights. A test clicks on every square in windows of five shapes, in 2D and 3D | 2026-12-26 |
| T-039 | Layout for narrow and tall windows: the panel moves below the board | 2026-12-26 |
| T-028 | Accessibility: keyboard, screen readers, contrast, less motion, larger texts. Not yet tried by somebody who depends on it | 2026-12-26 |
| T-034 | Check Steam's terms and its library against the GPL. The way is D-047 | 2026-12-26 |
| T-040 | Final 3D models of the pieces, above all the knight. Not yet seen by the owner | 2026-12-26 |
| T-042 | Open saved games by a double click, on all three systems. Tried on macOS and in Linux, not yet on Windows | 2026-12-26 |
| T-018 | Automatic board rotation for two players on one computer, with the pause from D-039 | 2026-12-26 |
| T-019 | Save, load and replay | 2026-12-26 |
| T-037 | English and Czech texts, prepared for more languages. The interface tests pass in both | 2026-12-26 |
| T-020 | Describe the network protocol: [PROTOCOL.md](PROTOCOL.md) | 2026-12-26 |
| T-023 | Chat with mute, block and child profile. The pictures for the chat are our own drawings | 2026-12-26 |
| T-024 | Position editor, variations, comments, game library, opening names | 2026-12-26 |
| T-025 | Control of Stockfish and other UCI engines, analysis and hints. Tested with Stockfish 19 | 2026-12-26 |
| T-027 | Dramatic mode: 11 animations, finale, skipping | 2026-12-26 |
| T-044 | "Sponsored by HARDWARIO" on the first screen, with a link (D-049) | 2026-12-26 |
| T-045 | Everything works with the keyboard alone, and a button on every screen shows the shortcuts (D-050) | 2026-12-26 |
| T-046 | Make the repository public. Before that: limit who can write to it, protect `main` and the release tags | 2026-12-26 |
| T-047 | A README that shows the game, with a film and pictures that a script can make again (`tools/readme-pictures.sh`), and a preview image for shared links | 2026-12-26 |
| T-050 | Calm background music and richer sound effects, each with its own switch and volume (D-055). Everything was made in code, until recordings replaced it (T-077). The music needed about 1.5 % of one processor core. The owner listened to it and wanted it quieter: a move is now about 15 dB louder than the music | 2026-12-26 |
| T-051 | A first picture with the name and the sponsor, as soon as the program runs. The board, the characters and the first 3D drawing are prepared behind it (`opening.rs`). On the owner's Mac it is there after 0.2 seconds, where the first screen used to need about 0.5. It stays for 1.4 seconds at least, and a key or a click ends it earlier (D-056) | 2026-12-26 |
| T-013 | The repository: git, GPL-3.0 licence file, artwork and brand notice, README, crate structure, sign-off check, checks on three systems, licence check, and the workflow for releases | 2026-12-26 |
| T-029 | Signed releases with the accounts of HARDWARIO (D-046), see [packaging](../packaging/README.md#signing). 1.0.0 was the first: signed for Windows, signed and accepted by Apple for macOS, and installed, used and removed on both | 2026-12-26 |
| T-048 | The download table and the release badge in the README, with new pictures | 2026-12-26 |
| T-052 | The Windows installer speaks Czech completely. In 1.0.0, eighteen of its texts were empty on a Czech Windows, because the packager has no Czech. They are now in `packaging/Czech.nsh`, and a missing text stops the build | 2026-12-26 |
| T-053 | Even clocks. Bevy takes the time at the end of the last picture, so after a sleep the clock was up to a second behind, and its seconds were 0.8 to 1.2 seconds long. Now they are 1.00 (`right_now` in `main.rs`, with a test). Every digit has the same width, so the time does not jump when there is a 1 in it. Noticed by the owner | 2026-12-27 |
| T-054 | Less work for the computer. Bevy runs its small tasks in one thread instead of ten, shadows are drawn once and only for the board, and hidden characters are not animated. On the owner's Mac, in a window of 1728 × 1080 points: 4.5 ms for a picture in 2D instead of 6.8, 5.5 ms in 3D instead of 7.8, and 3.3 ms of processor time instead of 9. While nobody moves and the clock runs, 1.4 % of one core instead of 4.2 % | 2026-12-27 |
| T-055 | Everything that can be clicked reacts to the pointer and shows the keyboard: pictures in the chat, gold buttons, choices, switches. The names of the players begin where the button above them does. Noticed by the owner | 2026-12-27 |
| T-056 | Tests with two players find only each other. A test had invited the owner in the middle of a real game on the same network, so tests now look for players under a name of their own | 2026-12-27 |
| T-057 | The menu of Linux Mint shows our icon at once. It showed a gear until the next login, because it looks for the icon before the system has updated its list of icons. Now the menu entry in the `.deb` package names the file itself. Tested on the desktop of Linux Mint 22.3 in a container, as an update and as a first installation. An AppImage cannot be built with such an entry, which the trial build for 1.0.1 found, so it keeps the name. Noticed by the owner | 2026-12-27 |
| T-058 | Nobody loses time to a dramatic scene (D-057). Before, only the turning board held the clock. This now also works against the computer, over a network and with a board that does not turn. In network games, both programs allow for it when they check the other one's time | 2026-12-27 |
| T-059 | The website [pawntale.org](https://pawntale.org) in English and Czech (D-058), in [`site`](../site/README.md). It recognizes the system and downloads the game with one click. Visitors choose who captures whom and see the scene, filmed in the game. Two boards show how a move goes from one computer straight to the other, a small board can be played with the keyboard only, and the game comes apart into its technologies. For search engines and AI assistants there are facts in a fixed form, questions and answers, and `llms.txt`. Tested in Chrome, Firefox and the engine of Safari, from 320 to 2560 pixels wide | 2026-12-27 |
| T-060 | The Windows installer has the picture, the name and the icon of the game, and "Sponsored by HARDWARIO" in the language of the installer (D-059). It is sharp on screens with small dots. The release test now clicks through it on a real Windows in English and Czech, takes pictures, and fails if something to click has no text. That would have found the empty checkbox of 1.0.0, which the owner saw on a Czech Windows | 2026-12-27 |
| T-061 | Version 1.0.1, signed and published: even clocks, no time lost during scenes, a faster game, the icon in Linux Mint and the complete Czech installer. The website offers it | 2026-12-27 |
| T-062 | The list of friends shows who is online or playing. The game asks only the friends in the list, and only while the player sees it. Blocked players and strangers get no answer | 2026-12-27 |
| T-063 | A privacy page for the website in English and Czech (D-060), with links from the end of every page and from the network settings of the game. It goes live with the next version, because it describes it: put the day of the release into `site/privacy.en.md` and `site/privacy.cs.md`, `site/publish.sh` asks for it | 2026-12-27 |
| T-064 | healthchecks.io watches our relay and sends an email to the owner when it has not worked for five minutes, or when its certificate ends within ten days, see [relay](../relay/README.md) | 2026-12-27 |
| T-065 | Legal review before 1.1.0. Every package now has the licence texts of all libraries inside it (`packaging/licences.py`), the AppImage no longer brings a system library under the LGPL, the website names the company as § 435 of the Czech Civil Code asks, the logos of Apple and Microsoft are gone (D-062), the web fonts keep their licence, the game says that it comes without a warranty, and the privacy notice covers American companies, the right to object and the rules of our server | 2026-12-27 |
| T-066 | "Copyright (C) 2026 HARDWARIO a.s." and the licence in every source file, in the programs and on the website (D-063). `tools/licence-lines.sh` checks that new files have it | 2026-12-27 |
| T-067 | Version 1.1.0, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.1.0): only our own server for games over the internet, friends who are online, the privacy page, the licences of all libraries, and a Windows installer that looks like the game. The website offers it | 2026-12-27 |
| T-068 | The test of the Windows installer waits until a page is drawn. It once read a page too early and reported a checkbox without a text, which was there a moment later | 2026-12-27 |
| T-069 | "Made by HARDWARIO" instead of "Sponsored by": in the game, in the Windows installer and on the website (D-064) | 2026-12-27 |
| T-070 | Version 1.1.1, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.1.1), with T-069 | 2026-12-27 |
| T-075 | Version 1.2.0, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.2.0), with T-073 and T-074. The website shows the new characters and three films of the cinema without blood | 2026-12-28 |
| T-076 | Characters that suit players from nine years on (D-067). Asked for by the owner on 2026-12-28. Six figures, one file each, made by the scripts in `tools/characters` from free bodies, clothes and movements. One picture for all colours of a figure (WebP inside the file). They appear and vanish in embers (`costume.rs`, `effects.rs`). Tests check that every movement and bone is in the files. The owner liked them in the trailer on 2026-12-29. The README, the website, the Windows installer and `docs/images/social-preview.png` show them. The owner uploaded the last one to GitHub | 2026-12-29 |
| T-077 | Recorded sounds and instruments (D-068). Asked for by the owner on 2026-12-28. 85 files in `assets/sounds` for 38 sounds, and 20 single tones in `assets/music`, together 4.3 MB. `sound.rs` reads them with `lewton`, plays them a little different each time, never the same one twice in a row, and makes the music quiet while the orchestra plays. The owner liked them in the trailer on 2026-12-29 | 2026-12-29 |
| T-078 | A trailer of 82 seconds for the website, with music of its own and without blood. Asked for by the owner on 2026-12-28. All characters and sounds are those of version 1.3.0. The first one had 59 seconds, and the owner found it too fast to read. The new one shows the four ways to play, and the owner approved it on 2026-12-29. In its last cut, the scenes run into each other: the camera glides from one way to play to the next, and the flat board tips over into 3D. No large part of the picture flashes more than three times in a second. The texts and the windows of the game are in English on the English page and in Czech on the Czech one. There are also two vertical ones for social media, in both languages, which are not on the website. It is cut by hand, so `site/films.py` cannot make it, see [site](../site/README.md) | 2026-12-29 |
| T-079 | Version 1.3.0, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.3.0), with T-076, T-077 and T-078. The compiler for the Windows and Linux packages is fixed now: Rust 1.101 got into our build by itself, and the game that it made crashed at once on a real Windows. The test on GitHub found it before anything was published | 2026-12-29 |
| T-080 | The window for inviting somebody fits at every width. A group of buttons is one piece for egui, so it ran over the right edge instead of moving to the next line, and all panels below became too wide with it. `labelled_choice` and `labelled_value` in `ui/look.rs` move a label and its buttons down together, and a test tries it at 200 widths in both languages. Found while filming the trailer. The first screen of a narrow window does not show a tiny board at its edge any more. In version 1.3.1 | 2026-12-29 |
| T-081 | Version 1.3.1, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.3.1), with T-080 | 2026-12-29 |
| T-084 | Version 1.4.0, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.4.0), with T-082. The website shows six of the seven new endings | 2026-12-31 |
| T-085 | Version 1.5.0, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.5.0), with T-083. The website has a section with all five sets of characters | 2026-12-31 |
| T-087 | Version 1.5.1, signed and [published](https://github.com/hardwario/pawntale/releases/tag/v1.5.1), with T-086 | 2027-01-01 |
| T-031 | Dropped: the Steam version (D-065) | 2026-12-27 |
| T-012 | Installable packages for Windows, Linux and macOS, including Stockfish. All are built, installed and used on GitHub, on real Windows, macOS and Linux systems. The owner installed 1.0.0 on a Czech Windows computer with a graphics card and speakers, and confirmed that the 3D board and the sound are smooth | 2026-12-27 |
| T-026 | Computer opponent: our own beginner levels, Stockfish for the stronger ones. Ten levels, and each one beats the one below it in most games. The owner tested the first levels with beginners and found them good. To consider later: with ten minutes on the clock, level 10 thinks for about 35 seconds about its first move | 2026-12-27 |
| T-030 | Our own relay at `relay.pawntale.org`, on a server of HARDWARIO in Frankfurt (D-029), see [relay](../relay/README.md). It starts by itself, renews its certificate, and its log has no addresses of players and goes back 14 days at most. It is the only server that the game uses (D-061). It comes with the next version | 2026-12-27 |
| T-049 | Dropped here: papers about the copyright are an internal matter of HARDWARIO (D-052) | 2026-12-26 |

## Results of the real version

**Tests** (all on one Mac)
- `tools/check.sh` runs about 150 unit tests, among them games between two copies over the local network. The network rules were also tried with 10,000 random games in which messages cross and connections break.
- `tools/check-ui.sh` uses the app like a person would, in about 35 seconds, see [tests/README.md](../tests/README.md). Two copies of the app also play a whole evening with each other: invitation, chat, taking back, declined draw, resignation, rematch, leaving.
- An invitation for the internet is ready after 0.4 to 3.4 s, and the friend is connected in 0.3 to 1 s.

**Load** (release build in a real window on the Mac)
- 0 to 1 % of one processor core while nobody plays, 4 % while waiting for a friend, 3 to 7 % while a clock runs. About 400 MB of memory.
- macOS does not slow down a window that is covered by others. A spinning circle on the invitation screen then used 2.6 cores. Now three dots change every 0.6 s, and no animation draws more than 125 times a second.

**T-012, packages** (built from commit 080b95b, all unsigned)

| System | Package | Size | Tested |
|---|---|---|---|
| macOS 11 or newer, Apple and Intel in one file | `.dmg` | 149 MB | Check, three scripts on both kinds of processor (Intel by emulation), double click |
| Linux, arm | `.deb` | 118 MB | In clean Debian 13: check, three scripts, file type, removing. Two of them playing with each other. Screen reader requests |
| Linux, arm | `.AppImage` | 114 MB | In Fedora 43: check |
| Linux, Intel | `.deb`, `.AppImage` | 122 and 117 MB | In Debian 13 and Fedora 43, by emulation: check |
| Windows, Intel | installer (`.exe`) | 99 MB | Under Wine: the app starts and finds its files. Installing, graphics and Stockfish need a real Windows |

"Check" means `pawntale --check`: all files are found, and Stockfish answers with a legal move. "Scripts" are those of `tools/check-ui.sh`.

**T-021, finding each other on a network**
- `iroh-mdns-address-lookup` 0.6.1 only asks on the network that leads to the internet. Two computers joined by a cable, or one that uses a VPN, did not find each other. Our own `neighbourhood.rs` asks on every network. Both understand each other. This should be reported to the authors of iroh.
- `packaging/test-network.sh` proves it with two Linux systems in containers: the old version fails in both cases, the new one plays the whole evening.
- Since version 15, macOS asks whether an app may use the local network, and blocks it until the player agrees. The package now carries a sentence that explains why. [Apple recommends](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy) a signature for this (T-029). Without one, macOS may ask again after an update. Not tested: what happens after a player has said no.
- After 15 seconds without anybody in sight, the app says what to check: the same network, no network for guests, and the permission of the system.

**Strength of the computer** (levels against each other with 20 ms per move, `compare_levels` in `pawntale-engine`)
- Each level wins 67 to 85 % of the points against the one below. Level 10, which is Stockfish without limits, wins every game against level 9.
- We do not know yet how the levels feel to people.

**T-034, Steam and the GPL** (what the pages say, no legal advice)
- [Valve's page on open source](https://partner.steamgames.com/doc/sdk/uploading/distributing_opensource) says that its library (the Steamworks SDK) does not go together with "copyleft" licences and names the GPL as the best-known example. If an app contains such code by others, it "MUST NOT" be distributed that way. Exceptions need the permission of the authors.
- The page only speaks about combining code with this library. It does not say whether a GPL app may be published without it. Such games exist on Steam (Battle for Wesnoth, according to one of its contributors).
- [Steam's terms for players](https://store.steampowered.com/subscriber_agreement/) forbid copying and changing the content, "except as otherwise permitted", among others by the terms of the single game. So the store page must name the GPL as the licence of the game, and link to the source code.
- Not read: the agreement for publishers, which is shown only to registered ones.

**T-028, accessibility**
- The whole game works with the keyboard alone: the tab key goes to every button, a white frame shows where it is, and the arrow keys move over the board. Moves can also be typed.
- Screen readers get a name for everything on the screen. The board tells them each move, and what stands on the square that the keyboard has reached.
- Bevy leaves screen readers on Linux out unless `accesskit_unix` is switched on. A test in the installed Linux package found that.
- bevy_egui 0.43.2 tells a screen reader what is there, but ignores what it asks for, such as pressing a button. The app now passes that on itself. This should be reported to its authors.
- Texts have a contrast of at least 4.5 on every background (WCAG 2, level AA), checked by a test. The settings offer larger texts, marks that differ in shape, and a calm mode without camera flights.
- Tried in the installed Linux package with a small program that does what a screen reader does: it could read everything and press buttons. On the Mac and on Windows only the same code was tested, not the way to the system.
- Still to test: a real screen reader, with somebody who uses one every day.

**T-042, double click**
- `.pawntale` files belong to the app. For PGN files it is only one of those on offer, so that it takes nothing from another chess program.
- macOS sends an event instead of an argument. winit 0.30.13 does not pass it on, and says in its documentation that an app may set its own delegate, although it sets one itself. `opened.rs` asks for the event directly.
- `cargo-packager` 0.11.8 can register file types on Windows, but forgets to remove them again. We do both ourselves.

**Known limits**
- On Windows and Linux, a double click starts a second copy of the app. Both share the settings, and the one that changes something last wins. Only one of them should be online.
- Friends can only invite somebody whose app is connected: after opening the invitation screen, or always if the new setting for it is on (off at first).
- An interrupted network game lives only in memory. Closing the app ends it.
- With about 25 players on one network, it can take 40 seconds until others see that somebody is busy.
- With everybody at our relay, no lookup server is needed (D-061).

## Prototype results

**T-009, board** (`prototypes/board`, tested on macOS only)
- egui and the 3D scene share one window without problems. The scene fills the whole window and the panels lie on top, so the stage light shines under them.
- The change from 2D to 3D works: the lens gets wider, the symbols fade and the pieces rise from the board.
- The board fits whole in windows of 960 × 640, 1280 × 800, 1920 × 1080 and 900 × 1000. In the tall one it is small (T-039).
- Clicks hit the right square in all tested views, checked by the program itself. The owner has played on it with a mouse.
- Black pieces need a light outline on dark panels, otherwise they disappear.
- A rook in the corner can cover a coordinate, or the coordinate is drawn over the rook. The real version should draw coordinates as part of the board (T-017).
- Release build on macOS before the characters were added: 77 MB, or 26 MB compressed, without Stockfish. It used about 260 MB of memory, and about 350 MB with the characters.
- With nobody touching it, the release build uses 0.5% of one processor core, or 7% while a clock runs. It sleeps until the displayed time changes. Changing Bevy's waiting time on every frame makes it draw without a pause, so it is changed only when needed.
- Bevy saves a black picture without any error if the screenshot target differs from the camera target, even only in scale.

- The camera walks around the centre of the board (D-043). Fitting the board into the window again on every frame made the turn look restless. A board left at an angle by hand is shown a bit smaller, so that no corner is cut off.
- On macOS, Bevy sometimes hangs for ever when it quits (2 of 8 tries). The drawing thread and the main thread wait for each other to close the window. Drawing in the main thread solves it: 0 of 64 tries. The real version must do the same.

**T-010, dramatic captures** (`prototypes/board`, [video](../prototypes/pawntale-captures.mp4))
- *Up to version 1.2.0, see D-067 and T-076 for the new ones.* The characters are from the Adventurers pack by Kay Lousberg (KayKit) under CC0, so they may be used, changed and sold, also without naming the author. We will name the author anyway. The licence file is next to the models.
- Format: glTF (`.glb`) with animations. Bevy plays it without any extra library. We keep only the animations we use, which makes the four characters less than 4 MB (`assets/characters/slim.py`).
- Four characters play six pieces: rogue (pawn), knight (knight and king), mage (bishop and queen), barbarian (rook). Kings and queens wear a crown.
- The program dyes the clothes when it starts (D-042). It needs only one file for each character, and skin, hair and weapons keep their colours. New colours are a matter of one table, `shades` in `drama.rs`.
- The full scene takes 4 to 5 seconds, the short one about 2 (D-044). A click, space or escape ends it at once, and so does the next move or taking the move back.
- What makes the full scene readable: the camera sees the fight from the side, and pieces in front of it duck. In the short scene the camera does not move. From the top view the camera comes down for either scene and returns.
- Tested by filming 13 captures, among them en passant and a promotion, and by interrupting scenes in three ways (skip, take back, select another piece). After each one the program compares the board with the game.

**T-011, network** (`prototypes/net`, both players on one Mac)
- Local network without any server: the other player was found by name in 0.7 s. Discovery can carry the player name.
- Internet: ready after 1 to 3.4 s. A complete game with chat went through directly and also through a relay only.
- Relay-only play works in iroh 1.7.0 when both sides use it. A message there and back took 0.05 to 0.13 s (D-038).
- An illegal move from the other side was refused. No honest time was doubted.

**T-012, packages** (now in `packaging`, results of the prototype)

| System | Package | Size | Tested |
|---|---|---|---|
| macOS 11 or newer, Apple and Intel in one file | `.dmg` | 134 MB | Fully, on both kinds of processor (Intel by emulation) |
| Linux, arm | `.deb`, `.AppImage` | 109 and 106 MB | Fully, `.deb` in clean Ubuntu 24.04 and `.AppImage` in Fedora 45, without a graphics card |
| Linux, Intel | `.deb`, `.AppImage` | 112 and 108 MB | `.deb` in clean Debian 13, with four of the seven views, because emulation is slow. `.AppImage` in Fedora 43: files and Stockfish only |
| Windows, Intel | installer (`.exe`) | 94 MB | Only that the app starts and finds its files. Installing, graphics and Stockfish need a real Windows |

"Fully" means: installed like a user would, all files found, Stockfish answers with a legal move, seven views drawn and their clicks checked.

- One command per system makes the packages on one Mac: `packaging/build.sh`. Linux and Windows are built in a container. For real releases, GitHub's machines are the better place: they need no emulation and can also install the Windows package (T-013).
- The tool is `cargo-packager` 0.11.8. It works, but we had to correct file permissions in the AppImage, and its last release was in November 2025. We should watch whether it is still maintained.
- `pawntale --check` tells whether an installed copy is complete: it reads all characters and asks Stockfish for a move. It found the Stockfish problem below and belongs in the real version. Drawing the board from an installed copy found the graphics problem.
- An installed copy takes about 180 MB, of which Stockfish 19 takes 100 MB. Its archive contains the source code, so every package carries the licence and the source of exactly this version, as the GPL asks.
- **Stockfish on Intel Macs:** the official file holds the neural network only in the Apple half, and the Intel half finds it by its position in the file. Signing moves it, and then Stockfish quits on every Intel Mac. `packaging/mac_engine.py` corrects the position and proves it with the network's checksum.
- **Graphics drivers on Linux:** Bevy asks the driver for everything it offers, also for ray tracing. With the software driver in Fedora 45 the app then did not start. We switch all experimental features off.
- **Missing files:** the app drew without a pause when a character file was missing, which kept a whole processor core busy. Now it goes on with plain captures and rests.
- The app identifier is `com.hardwario.pawntale` (D-048). It must never change after the first release.
- The Windows installer is set up to work without administrator rights (not yet tried). On Linux the program needs glibc 2.35, so Ubuntu 22.04, Debian 12 or newer.

## Decisions awaited

| No. | Question | Recommendation | Why | Needed by |
|---|---|---|---|---|
| – | None at the moment | | | |

## Decisions done

Made on 2026-12-25, unless a line says otherwise. D-001 to D-012 come from the original brief, the rest from the interview and the approval of the vision.

| No. | Decision |
|---|---|
| D-001 | Ferromate is open source under the MIT licence. **Replaced by D-034** (licence) and D-023 (name) |
| D-002 | It is written in Rust |
| D-003 | Three ways to play: one computer, local network with fast discovery and setup, internet |
| D-004 | Internet play is peer to peer over iroh |
| D-005 | Published on GitHub, with releases for Windows, Linux and macOS |
| D-006 | Players connected peer to peer can chat |
| D-007 | All chess rules are implemented. Easy to use, with features that professionals recognise |
| D-008 | The board has a 2D top view and can be rotated in 3D. It turns automatically when local players swap |
| D-009 | Optional dramatic mode for children: on a capture, pieces turn into realistic characters |
| D-010 | Moves are recorded with timestamps and symbols. Games can be saved, shared and replayed |
| D-011 | Commercial distribution must stay possible. **Limited by D-019 and D-034:** selling is possible, the App Store is mostly given up |
| D-012 | Vision before implementation. Work is tracked in numbered markdown lists |
| D-013 | egui for the interface, inside Bevy for the 3D scene |
| D-014 | Families and friends have priority on the first screen, professional tools are one step away |
| D-015 | A computer opponent comes in v0.3: Stockfish for strong levels, hints and analysis, our own simple player for beginner levels |
| D-016 | Dramatic mode is adventurous and a bit funny, without blood. From version 1.2.0 to 1.3.1, the cinema was an exception (D-066). Since D-071 there is none |
| D-017 | Only invited or nearby players. No accounts, no public lobby |
| D-018 | The 2D view shows flat symbols that fade into 3D pieces |
| D-019 | GPL code may be built into the app |
| D-020 | The move list shows simple and standard notation side by side, in a collapsible panel |
| D-021 | `shakmaty` handles the chess rules |
| D-022 | Games are saved as PGN and in our own format |
| D-023 | The new name is Pawntale, provided the trademark search is clean |
| D-024 | Our artwork is CC BY 4.0, name and logo are reserved |
| D-025 | Contributors sign off their commits (DCO), no contributor agreement |
| D-026 | In network games each player's own computer measures their time, the other side checks that it is plausible |
| D-027 | A child profile allows ready-made phrases and emoji only. Everyone else has free text, mute and block |
| D-028 | Animations never delay the clock. They can be skipped and are off by default in fast games. The part about the clock is replaced by D-057 |
| D-030 | Who owns the project. **Replaced by D-048 and D-052** |
| D-031 | English and Czech from the start, prepared for more |
| D-032 | GitHub first, then possibly a paid Steam version after dramatic mode works. **Replaced by D-065** |
| D-033 | Success means a great open-source game. Side income is welcome but does not drive the plan |
| D-034 | GPL-3.0 for all our code. Replaces D-001 |
| D-035 | Our own game format is one file with the complete PGN inside, plus optional chat, replay settings and theme |
| D-036 | The licence is "GPL-3.0 or later" |
| D-037 | The visual style is the one from the screen sketches: night blue with warm stage light, a chess game as a small theatre |
| D-039 | The board turns to the other player 500 ms after the animated move has finished. Decided after trying the prototype. It is off by default since D-073 |
| D-040 | A piece that the selected piece can capture is shown by a light red square (`#FF9E9E` on light, `#D8606A` on dark squares), not by a circle. Free squares keep the dot |
| D-041 | When two people share a computer and the board turns, the next player's clock starts only when the board has turned |
| D-042 | Both sides have the same characters in dramatic mode. Light clothes mean White, dark clothes mean Black. No skeletons |
| D-038 | The child profile always plays through a relay, so that players cannot see each other's IP address. Everyone else can switch this on in the settings |
| D-043 | While the board turns, its centre stays in place and its size does not change. The turn takes 0.9 seconds, with a soft start and stop |
| D-044 | Dramatic captures have two lengths. The child profile gets the full scene of 4 to 5 seconds, with the camera close by. Everyone else gets about 2 seconds with a still camera. Both can be changed or switched off. **Replaced by D-071** |
| D-045 | Gold means "to move". The player to move has a gold outline, a gold label ("White to move") and a gold clock |
| D-046 | Releases are signed with the accounts that HARDWARIO already has, for Windows and macOS. Decided on 2026-12-26 |
| D-048 | HARDWARIO a.s. publishes Pawntale. The repository is in its GitHub account, it signs the releases and owns the domain, and it may run a relay (D-029). It is therefore the publisher in the installation packages, and the identifier is `com.hardwario.pawntale`. Decided on 2026-12-26 |
| D-049 | The first screen says "Sponsored by" with the HARDWARIO logo, which leads to its website. The same line is in the settings. The logo is a trademark, so it is a separate file that changed versions have to delete ([NOTICE](../NOTICE.md)). Decided on 2026-12-26. The words are now those of D-064 |
| D-050 | The whole game can be controlled with the keyboard, and a visible button shows the shortcuts. Decided on 2026-12-26. Single letters can be switched off, because they get in the way of voice control |
| D-051 | The repository is public from 2026-12-26. Before that, writing to it was limited to the administrators, and `main` and the release tags were protected. Decided on 2026-12-26 |
| D-052 | Pawntale belongs to HARDWARIO a.s., with the copyright and the name. People outside HARDWARIO keep the copyright to what they contribute (D-025), and the licence stays the same (D-034) |
| D-053 | A person has to approve every signing on GitHub, as in the other apps of HARDWARIO. Set up on 2026-12-26, the owner can still change it |
| D-054 | The first release is 1.0.0. The relay of HARDWARIO (D-029) is not there yet, so it starts with the public relays of iroh. Decided on 2026-12-26 |
| D-055 | The game has background music for concentration and richer sound effects. Players switch them on and off separately, and the music stays well below the effects. Both are part of 1.0.0. Decided on 2026-12-26 |
| D-056 | The game begins with its name and "Sponsored by" with the HARDWARIO logo while the rest is loaded. Decided on 2026-12-26. The words are now those of D-064 |
| D-057 | The time of a dramatic scene does not count. The next player's clock starts when the scene of the last move is over or skipped, after 8 seconds at the latest. Watching a scene again costs time as usual. Replaces the first part of D-028. Decided on 2026-12-27 |
| D-058 | The game has a website at `pawntale.org`, in the Cloudflare account of HARDWARIO: recognition of the system, a download with one click, animations, the main features, and "Sponsored by HARDWARIO". Decided on 2026-12-27. The words are now those of D-064 |
| D-059 | The Windows installer shows a scene from the game, our icon and the sponsor instead of the pictures of NSIS. In the version after 1.0.1. Decided on 2026-12-27. The words are now those of D-064 |
| D-029 | The game uses a relay of HARDWARIO, `relay.pawntale.org`, on a droplet at DigitalOcean with 1 processor and 2 GB of memory. Decided on 2026-12-27. The public relays of iroh were to be the backup, until D-061 |
| D-061 | Only our own server for games over the internet: no public relays, no lookup server of the makers of iroh, no public name servers, and no setting for another relay. So version 1.0.1 and the next one cannot play with each other over the internet, and if our relay is down, nobody can start a game there. Decided on 2026-12-27 |
| D-062 | No logos of Windows and macOS on the website, only our own sign for a download. Apple and Microsoft do not allow their logos there without a contract. Their names in words are fine. Decided on 2026-12-27 |
| D-063 | The copyright line is "Copyright (C) 2026 HARDWARIO a.s." everywhere. The public history begins with version 1.1.0, and 1.0.0 and 1.0.1 are no longer offered. Decided on 2026-12-27 |
| D-064 | The game, the installer and the website say "Made by HARDWARIO", in Czech "Vytvořilo HARDWARIO", because it is a project of HARDWARIO (D-052). Decided on 2026-12-27 |
| D-065 | No version on Steam. Replaces D-032 and answers D-047, the question whether to publish there without Steam's own library. Decided on 2026-12-27 |
| D-066 | Blood and cruelty are allowed in the cinema, and only there. Somebody has to switch it on in the settings and confirm a warning that it is not suitable for children. The child profile does not offer it, and does not show it even if the file with the settings says so. Everybody else keeps scenes without blood (D-016). Decided by the owner on 2026-12-28. **Replaced by D-071** |
| D-067 | The characters are for players from about nine years on. They have real proportions, worn steel and heavy cloth, and nothing that looks like a toy or a party. They still wear their chess pieces. Decided by the owner on 2026-12-28 |
| D-068 | Sounds and instruments are recordings, not computed. Only recordings under CC0 or in the public domain, and from places that allow programs to fetch them. Replaces what T-050 says about sounds made in code. Decided by the owner on 2026-12-28 |
| D-069 | A person is the author of every commit and signs it off. An AI that helped is named in the line `Assisted-by`, as in the Linux kernel, and no longer in `Co-Authored-By`. The old commits stay as they are. The README says how the game was made. Decided by the owner on 2026-12-30 |
| D-070 | The licence stays "GPL-3.0 or later" (D-034, D-036). The libraries `shakmaty` and `pgn-reader`, which are built into the game, need it. Decided by the owner on 2026-12-30 |
| D-071 | No blood and no cruelty anywhere, also not for adults. Replaces D-066, and the two lengths of D-044. Captures have three choices: plain chess, quick scenes and cinema mode. Cinema mode is the default for everybody, also in the child profile, and has no warning. Serious players choose plain chess and never see a character. Decided by the owner on 2026-12-31 |
| D-072 | The first start asks how captures should look, with a preview on the real board. The answer can be changed in the settings, where the same page opens. Decided by the owner on 2026-12-31 |
| D-073 | The board does not turn by itself any more, until somebody switches it on. This also changes once for everybody who has played an older version. D-039, D-041 and D-043 say how it turns. Decided by the owner on 2026-12-31 |
| D-074 | The characters have voices: a short "hup" before the blow, and a surprised "oh" from the one who loses. They are quieter than the blows, nobody screams, groans or laughs at the other one, and each says one thing at most in a scene, because voices must not intimidate anybody. No words, so they need no translation. Only recordings, as D-068 says. They can be switched off alone. Decided by the owner on 2026-12-31 |
| D-075 | Four more sets of characters besides the knights: samurai, vikings, robots and Greek legends. All of them follow D-067 and wear their chess pieces. Decided by the owner on 2026-12-31 |
| D-076 | Moves cannot be planned while the other player thinks, until somebody switches it on. A planned move is played at once, whatever the other player does, and children lose pieces that way. Decided by the owner on 2026-12-31 |
| D-060 | What we tell players about privacy: a page on the website, in English and Czech, that says who learns what and for how long. The owner approved the words for HARDWARIO on 2026-12-27. The data processing agreements with DigitalOcean and Cloudflare are part of their terms |
