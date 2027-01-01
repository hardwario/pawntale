# Packages

```
packaging/build.sh mac            # or linux-arm, linux-intel, windows
```

The packages appear in `target/packages`, with Stockfish and all licences inside. The Mac version needs a Mac and `cargo install cargo-packager --version 0.11.8 --locked`. The others need only Docker, on any computer. The first build of each takes about ten minutes.

The compiler is fixed in the [Dockerfile](Dockerfile). After changing it, start the workflow **Release** by hand and wait for its test on Windows. Wine did not notice that Rust 1.101 makes a game that crashes on a real Windows.

`pawntale --check` tells whether an installed copy is complete: it reads all character files and asks Stockfish for a move.

| Test | What it does |
|---|---|
| `packaging/test-mac.sh <dmg> <folder>` | Copies the app out of the disk image, checks it and plays with it, on Apple and Intel processors |
| `packaging/test-linux.sh <image> <package> <folder> [platform]` | The same in a clean Linux container, then removes the package. Example: `packaging/test-linux.sh debian:13 target/packages/Pawntale-Linux-arm64.deb /tmp/pictures` |
| `packaging/test-network.sh <deb> <folder>` | Lets two Linux containers find each other and play, without internet and with a VPN. Takes about four minutes |
| `packaging/test-windows-real.ps1 <setup.exe> <folder>` | Installs, checks, uses and removes it on a real Windows. With `-Signed` it also checks the signatures. First `look-at-installer.ps1` clicks through the installer in English and Czech, takes pictures of its pages, and fails if something to click has no text |
| `packaging/test-windows.sh <setup.exe>` | Unpacks the installer and runs the check under Wine. Installing, Stockfish and graphics need a real Windows |

`icons/make.sh` makes the icon files from `icon.svg`, and from `small.svg` for the smallest sizes. `installer/make.py` makes the pictures of the Windows installer, with a scene from the game (`picture.stage`).

A double click opens `.pawntale` files on every system. For PGN files the app is only one of those on offer, because many people have another chess program. An AppImage registers nothing.

## Publishing a release

1. Set the new version in `Cargo.toml` and describe the changes in `CHANGELOG.md`.
2. Try it without publishing anything: start the workflow **Release** by hand (`gh workflow run release.yml`). It builds and tests everything, unsigned.
3. Tag the commit with the version and push the tag, for example `git tag v1.0.0 && git push origin v1.0.0`. Only administrators of the repository can do this.
4. The two signing jobs wait for a person: open the run, **Review deployments**, **signing**, **Approve and deploy**. Approve only a tag that you know about. If one of them fails because of a broken download, `gh run rerun <run> --failed` repeats only that job, and it needs the approval again.
5. The workflow installs the signed packages, tries them, and makes a draft of the release. Download the files, compare the checksums (`shasum -a 256 -c <file>.sha256`), and publish the draft.
6. Publish the [website](../site/README.md) again, so that it shows the new version.

If a job fails, correct the cause and run only the failed jobs again (`gh run rerun <number> --failed`).

The names of the files contain no version, so these links always lead to the newest release. They belong into the main README after the first one:

| System | Link |
|---|---|
| Windows 10 and 11 | `https://github.com/hardwario/pawntale/releases/latest/download/Pawntale-Windows-Setup.exe` |
| macOS 11 or newer | `https://github.com/hardwario/pawntale/releases/latest/download/Pawntale-macOS.dmg` |
| Linux, Intel and AMD | `…/Pawntale-Linux-x86_64.AppImage` and `…/Pawntale-Linux-amd64.deb` |
| Linux, ARM | `…/Pawntale-Linux-aarch64.AppImage` and `…/Pawntale-Linux-arm64.deb` |

## Signing

Without a signature, Windows and macOS warn before they open a downloaded program, or refuse to. Releases are signed with the accounts of HARDWARIO, only on GitHub and only for tags `v*`. Packages that you build yourself are not signed. Linux packages have no signature, only a checksum.

A build runs code from every library we use. That is why the jobs that build never see a key, and the jobs that sign build nothing: they get the finished parts.

**Windows** (job `sign-windows`), with [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/):

1. `pawntale.exe` and `uninstall.exe`. NSIS writes the uninstaller while it makes the installer, so it runs once before and once after this step (`windows_parts.py`).
2. The installer `Pawntale-Windows-Setup.exe`, which is made of the signed programs.

`pawntale-stockfish.exe` stays as its authors published it. The certificates are valid for a few days only. The timestamp keeps the signatures good after that. New programs have no reputation at Microsoft yet, so SmartScreen may still ask for the first downloads.

**macOS** (job `sign-macos`), all in `sign-mac.sh`:

1. `pawntale-stockfish` inside the app. Apple accepts no program in an app without the signature of the same company. Signing moves the neural network in the file, and `mac_engine.py` corrects its position.
2. `Pawntale.app`. Apple checks it (notarization), and the result is stapled to it, so that it opens without internet.
3. The disk image `Pawntale-macOS.dmg`, made of this app: signed, checked by Apple and stapled as well.

| Setting | Value |
|---|---|
| Environment on GitHub | `signing`, only for tags `v*`, needs an approval |
| Its variables | `AZURE_CLIENT_ID`, `AZURE_TENANT_ID`, `AZURE_SUBSCRIPTION_ID`, `APPLE_API_KEY`, `APPLE_API_ISSUER` |
| Its secrets | `APPLE_CERTIFICATE` (`.p12` in base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_KEY_P8` |
| App in Azure | `github-codesign`, federated credential `github-pawntale-signing` |
| Its subject | `repo:hardwario@28539912/pawntale@1512624296:environment:signing` |
| Artifact Signing | account `hardwario`, profile `hardwario`, `https://weu.codesigning.azure.net/` |

**The Apple certificate expires on 2027-11-18.** The Account Holder of the team then uploads a new signing request at developer.apple.com, and the new `.p12` goes into `APPLE_CERTIFICATE` and `APPLE_CERTIFICATE_PASSWORD` of every repository that signs. The key for notarization also serves other projects, so never revoke it because of this one.
