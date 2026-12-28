#!/usr/bin/env bash
# Reuses an actual generated signed interaction+audio output, never a user APK.
set -euo pipefail
umask 077
if [[ $# != 1 ]]; then exit 1; fi
actual=$(realpath -- "$1")
[[ $(basename -- "$actual/synthetic-fixture.apk") == synthetic-fixture.apk ]]
tools=$(cd -- "$(dirname -- "$0")/../../../tools" && pwd)
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
mkdir -- "$stage/private" "$stage/private/convert-in"
private="$stage/private"
for file in frame.ppm frame.rgba frame.commands live-jni.txt signing.txt translated-classes.txt session-audio.wav; do
    cp -- "$actual/$file" "$private/"
done
cp -r -- "$actual/session-frames" "$private/"
cp -- "$actual/synthetic-fixture.apk" "$private/convert-in/fixture.apk"
grep -F 'Signer #1 certificate DN: CN=DDB Authored Synthetic Fixture' "$private/signing.txt" >/dev/null
unshare -Urn -- python3 - "$private/session-audio.wav" <<'PY'
from pathlib import Path
import sys, wave
p = Path(sys.argv[1])
with wave.open(str(p)) as f:
    assert (f.getnchannels(), f.getsampwidth(), f.getframerate(), f.getnframes()) == (2,2,48000,144000)
    original = f.readframes(144000)
data=bytearray(p.read_bytes())
assert len(data)==44+len(original)
data[44] ^= 1  # Change only a PCM sample; preserve valid header, rate and length.
p.write_bytes(data)
with wave.open(str(p)) as f:
    assert (f.getnchannels(), f.getsampwidth(), f.getframerate(), f.getnframes()) == (2,2,48000,144000)
    assert f.readframes(144000) != original
PY
if bash "$tools/../runtime/android/publish-fixture.sh" "$private" "$stage/rejected" interaction-audio > "$stage/bad.stdout" 2> "$stage/bad.stderr"; then
    echo 'Correctly shaped but wrong PCM unexpectedly published.' >&2
    exit 1
fi
[[ ! -e "$stage/rejected" && ! -L "$stage/rejected" ]]
grep -F 'Session frame 4' "$stage/bad.stdout" >/dev/null
grep -F 'Session PCM sample bytes do not match the authored oracle' "$stage/bad.stderr" >/dev/null
cp -- "$actual/session-audio.wav" "$private/session-audio.wav"
bash "$tools/../runtime/android/publish-fixture.sh" "$private" "$stage/accepted" interaction-audio >/dev/null
cmp "$actual/session-audio.wav" "$stage/accepted/session-audio.wav"
cmp "$actual/session-frames/frame-4.rgba" "$stage/accepted/session-frames/frame-4.rgba"
echo 'Valid WAV format with one wrong PCM sample was rejected before any output; exact WAV and frames publish.'
