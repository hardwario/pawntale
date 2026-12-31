# Tests of the interface

These scripts use Pawntale like a person would: they click on buttons by their name, drag pieces, type, and look at what is on the screen. The app draws into pictures instead of a window, so nothing appears on your screen and your mouse stays free.

```
tools/check-ui.sh                        # all scripts that need no internet and no Stockfish
tools/check-ui.sh dialogs pairs/nearby   # only some of them
PAWNTALE_LANGUAGE=Czech tools/check-ui.sh
PAWNTALE_ENGINE=/path/to/stockfish tools/check-ui.sh engine/computer engine/analysis engine/strong
```

Copies under test find only each other on the network, never people who are playing.

At its first start, the game asks how captures should look. In all scripts but `ui/first-start`, somebody has already answered: `check-ui.sh` writes `"asked":true` into the settings.

The pictures and a log for each script go to `target/ui/<language>`. If a script fails, `failed.png` shows the screen at that moment.

| Folder | Contents |
|---|---|
| `ui` | One copy of the app |
| `pairs` | Two copies that play with each other at the same time. `internet` needs a connection to the internet |
| `engine` | Needs Stockfish |
| `readme` | Pictures for the main README, made with `tools/readme-pictures.sh`, and the one that people see when somebody shares a link, made with `tools/social-preview.py` |

## Commands

One command per line. `#` starts a comment. Text with spaces goes in quotation marks. `@resign` stands for the text called `resign` in `texts.rs`, in the language that is set, and `@n` for the name of the knight. Times are in seconds, except for `wait`, which counts pictures. There are 30 pictures per simulated second.

| Command | Meaning |
|---|---|
| `opening` | Only as the first command: the script begins with the first picture, which is otherwise skipped |
| `size 1280 800` | Size of the window |
| `click "Home"`, `click @resign 1` | Clicks on something with this name. A number picks the second, third... one |
| `point`, `scroll "Name" -300` | Moves the pointer there, or turns the wheel there |
| `square e2 e4` | Clicks on squares |
| `hold "Home"` | A click that lasts longer than a second, as small children do it |
| `drag e2 e4`, `arrow e2 e4`, `right e4` | Drags with the left button, drags with the right button, clicks with the right button |
| `hold e2 e4`, `release` | Drags a piece and holds it in the air, then lets it go |
| `type "text"`, `key Enter`, `key Shift+Q` | Keyboard. `Alt+` and `Command+` work too, and the latter means Ctrl on Windows and Linux |
| `focus "Home"` | Presses the tab key until this has the keyboard |
| `press "Home"` | A click as screen readers do it, without a pointer |
| `moves e4 e5 Nf3` | Plays moves at once, to get to a position quickly |
| `set captures Cinema` | Changes a setting, with the names from `settings.json` |
| `answer /path/file` | What the next file dialog returns |
| `drop path/file` | Drops a file on the window |
| `real-time` | From now on, time runs as it does for people. Needed for engines and networks |
| `wait 30`, `settle` | Waits for 30 pictures, or until nothing moves any more |
| `until "text" 20`, `until-gone "text" 20` | Waits until this text is there or gone, at most 20 seconds |
| `until-moves 4 20`, `until-at 7 20` | Waits until the game has 4 half-moves, or until the board shows the position after the seventh |
| `freeze 15` | The whole program stands still for 15 seconds, as if the computer had fallen asleep. Not on Windows |
| `actors` | Waits until the characters are loaded |
| `fate Storm` | The next victims in the cinema end like this: Throw, Hollow, Stone, Storm, Freeze, Whirl or Abyss |
| `save-invitation file`, `paste-file file` | How two copies pass on an invitation |
| `expect "text"`, `expect-not "text"` | This must be on the screen, or must not |
| `expect-moves e4 e5`, `expect-at 0` | The game must have exactly these moves, or the board must show this position |
| `expect-board` | Every piece that is drawn must stand where it stands in the game, and nothing of a scene may be left |
| `expect-clicks` | A click on any square must hit that square |
| `expect-opened "https://..."` | This was the last page or folder that the app wanted to open outside. In tests, nothing is really opened |
| `shot name` | Saves a picture |
| `bare 0 0 1280 720` | From now on, pictures show only the board, in this part of the window. For films |
| `film name`, `cut` | Saves every picture until `cut` |
| `labels` | Prints everything on the screen that has a name |
