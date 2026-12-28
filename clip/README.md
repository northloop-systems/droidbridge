# AmongUsClip

One program that downloads the official Android version of Among Us, prepares it
and runs it on Linux with DroidBridge. The game is not part of the program: it is
fetched from a mirror (APKPure), and used only if Innersloth signed it.

## Install (Arch, Ubuntu 24.04 or newer)

Put `amongusclip` and `install.sh` in one folder and run `./install.sh`. It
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

AmongUsClip updates itself from a feed whose address and key are set when it is
built. Without them it does not. To publish version 0.2.0:

    openssl genpkey -algorithm ed25519 -out release.pem    # once; keep it private
    export AMONGUSCLIP_KEY=$(openssl pkey -in release.pem -pubout -outform DER | tail -c 32 | xxd -p -c 64)
    export AMONGUSCLIP_FEED=https://example.org/amongusclip.json
    # raise the version in Cargo.toml, build, upload the program, then:
    echo '{"version":"0.2.0","url":"https://example.org/amongusclip-0.2.0","sha256":"..."}' > amongusclip.json
    openssl pkeyutl -sign -rawin -inkey release.pem -in amongusclip.json | xxd -p -c 200 > amongusclip.json.sig

## Build

    DDB_BOOTSTRAP=... DDB_BIONIC=... DDB_JDK=... cargo build --release

`build.rs` explains the three inputs. It builds DroidBridge's runtime with the
repository's own tools and packs it into the program.

## Files

| Place | Contents |
| --- | --- |
| `~/.local/share/amongusclip/save` | your save; `save-practice` for `--practice` |
| `~/.local/share/amongusclip/games` | the game, by version, and its prepared copy |
| `~/.local/share/amongusclip/last-crash.log` | what happened, if the game stopped |
| `~/.config/droidbridge` | Google account, sound device and volume |
