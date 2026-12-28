# AmongUsClip

One program that downloads DroidBridge and the official Android version of Among
Us, prepares the game and runs it on Linux. Neither is part of the program.
DroidBridge comes from its GitHub releases and must have our signature; the game
comes from a mirror (APKPure) and must have Innersloth's.

## Install (Arch, Ubuntu 24.04 or newer)

Run `install.sh`, as a file or with `curl -fsSL ADDRESS/install.sh | sh`. It
downloads the latest release (or takes an `amongusclip` in the same folder),
installs missing system packages, puts the program in `~/.local/bin`, gets the
game ready and adds **Among Us** to the applications menu. `./install.sh
--uninstall` removes all of it except your saves.

`amongusclip --help` lists the options, such as `--practice` for an offline match.

## Updates

Every start looks for a newer Among Us and prepares it before playing. The
previous version stays until the new one has been played for a minute; if the new
one does not start, the previous one is used. Without internet, or if a download
is not genuine, the installed version starts. `--source URL` sets another download
address, `--file PATH` installs a bundle you already have.

AmongUsClip updates itself from the releases of `northloop-systems/amongusclip`.
Each has a small `amongusclip.json` that names the version and is signed with the
release key. This needs that repository to be public, or the `gh` program with
access to it. To publish a version, raise it in `Cargo.toml` and run `./release.sh`. The key is in
`~/.config/amongusclip/release.pem`. Keep a backup: installed copies accept
updates signed with that key only.

DroidBridge is updated the same way, from the releases of
`northloop-systems/droidbridge`. If a new one does not start the game, the
previous one is used. `tools/runtime-release/release.sh` publishes one, with the
version in the main `Cargo.toml`; `src/main.rs` there names what it needs.

## Build

    cargo build --release

## Files

| Place | Contents |
| --- | --- |
| `~/.local/share/amongusclip/save` | your save; `save-practice` for `--practice` |
| `~/.local/share/amongusclip/runtime` | DroidBridge |
| `~/.local/share/amongusclip/games` | the game, by version, and its prepared copy |
| `~/.local/share/amongusclip/last-crash.log` | what happened, if the game stopped |
| `~/.config/droidbridge` | Google account, sound device and volume |
