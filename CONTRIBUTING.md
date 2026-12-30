# Contributing

Thank you for helping. Please open an issue before you start something large, so that we can agree on it first. The [vision](docs/VISION.md) says where the game is going, and the [tracker](docs/TRACKER.md) lists what is planned and decided.

## Sign off your commits

There is no contributor agreement to sign, and you keep the copyright to your work. Instead, every commit needs a line in which you confirm the [Developer Certificate of Origin](DCO): that you wrote the change or may pass it on under our licence.

```
Signed-off-by: Your Name <you@example.org>
```

`git commit --signoff` adds it for you. The name and address must be the same as those of the commit's author, and they stay public. GitHub offers private addresses if you do not want to show yours.

## If an AI helped you

That is fine, most of Pawntale was made that way. Please say so in the commit, with the name of the tool and the version of the model:

```
Assisted-by: Claude:claude-opus-5-6
```

An AI is a tool and not an author, so please do not name it in `Co-Authored-By`. It cannot sign off either: you do, and you answer for the whole change.

## Before you send a change

```
cargo install cargo-deny --version 0.22.3 --locked   # once
tools/check.sh
tools/check-ui.sh
```

The first one checks the formatting, looks for common mistakes, runs the tests, checks the licences of all libraries, and checks the sign-off. The second one uses the app like a person would, see [tests/README.md](tests/README.md). On Windows, run it in Git Bash.

## Rules for the code

- `pawntale-core`, `pawntale-net` and `pawntale-engine` know nothing about graphics. The licence check also refuses Bevy there.
- A new library must have a licence that fits the GPL. The accepted ones are in `deny.toml`.
- Every source file begins with a line about the copyright and one about the licence, like the files next to it. If a new file is all your own work, put your name there.
- Artwork must be your own work under CC BY 4.0, or CC0. Say where it comes from in [NOTICE.md](NOTICE.md).
