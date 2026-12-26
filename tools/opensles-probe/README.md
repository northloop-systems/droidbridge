# OpenSL ES offline runtime compatibility

DDB provides a narrow, real ARM64 `libOpenSLES.so` for its authored
Bionic runtime, plus a reusable host-side packet decoder. OpenSL ES is
[deprecated for new Android apps](https://developer.android.com/ndk/guides/audio/opensl/opensl-for-android);
this layer exists for native ABI compatibility, not as a new audio API.
It does not access an audio device or play sound.

## Runtime contract

- The guest ABI exposes `slCreateEngine`, the actual pointer-valued
  `SL_IID_ENGINE`, `SL_IID_PLAY` and `SL_IID_ANDROIDSIMPLEBUFFERQUEUE`
  constants, the engine/mix/player Object and Engine C vtables, Play state,
  and Android simple queue Enqueue/Clear/GetState/RegisterCallback. Fixed
  one-engine, one-mix, one-player profile; unsupported slots are null.
  The accepted format is interleaved signed little-endian PCM16 stereo at
  48,000 Hz (48,000,000 milliHz), one or two queued buffers, 1–480 frames
  per buffer. Invalid format or overflow does not emit audio.
- A Bionic pthread sleeps on a condition variable while idle. PLAYING
  and a nonempty queue schedule delivery after the head buffer's frame
  duration. Pause retains queued buffers, stop also resets position, and
  Clear discards queued copies and resets the queue index. A change during
  the pacing sleep cancels that reservation. Resume starts a fresh interval.
  Transport sequence remains monotonic across Clear and engine recreation.
- An accepted packet advances position and frees its slot before the optional
  callback runs on the worker without the state mutex. The callback can
  query, refill, pause, stop, clear or destroy. External controls wait for an
  active transfer and callback. External destruction invalidates interfaces,
  suppresses uncommitted callbacks and joins the worker before returning.
  Callback-side destruction defers worker release until callback return.
  Keep callback data live until then. Callbacks must return without waiting
  on a thread blocked in a synchronous control or Destroy.
- Session transport: little-endian u32 `0x41554431` (AUDIO), then 16 bytes
  `{tag=1, index, count, payload_size}` (four little-endian u32).
  `index` starts at one and is strictly consecutive for the session.
  `count` is stereo frames, and `payload_size == count * 4 <= 1920`.
  The supervisor validates the header before reading any payload, calls
  `AudioCapture::accept_packet`, and sends little-endian u32 ACK=1 only
  on success. ACK=0 or EOF leaves the packet queued, no callback. A
  failed session must discard its candidate capture.
- Host code uses `compat/opensles/src/wire.rs` and `capture.rs` via the
  `ddb-opensles` crate's default `host` feature. `PacketHeader::decode`,
  `valid`, `AudioCapture::new(limit)` (up to 8 MiB), `accept_packet`,
  `pcm()`, `frames()`, `last_index()`, and `wav_header()` are
  independent of this proof runner. The caller owns bounded session storage
  and may publish the capture only after complete runtime success.
- For the integrated signed-APK regression, compile
  `tools/opensles-probe/src/guest.rs` as an AArch64 object with
  `--cfg authored_session --crate-type lib --emit=obj` and the pinned
  `ddb_sl_abi` rlib (see runner). Link it against the same built
  `libOpenSLES.so`; `ddb_run_authored_audio()` exercises the original
  generated test sequence and emits only production AUDIO messages.
  TEST records in the standalone regression are independent callback
  witnesses, never part of the runtime demultiplexer.

This is paced offline capture. Scheduling and host acknowledgment can add
latency. There is no hardware clock, mixer, resampling, recording or device
selection. The integrated fixture reserves its existing duplex session pipe
for audio during the authored sequence. Concurrent unrelated exchanges on
that pipe are unsupported. Pipe readiness waits time out after one second.
Transport failure stops playback and poisons the session. Discard candidate
output and never retry an ambiguous transfer. No guest pointer crosses the pipe.

## Pinned ABI provenance

The declarations and constants were independently implemented from Google's
[NDK r26 sysroot SLES headers](https://android.googlesource.com/toolchain/prebuilts/ndk/r26/+/813a4b2cfc8aaae08d5a0e10df098a7d690dbae1/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/include/SLES)
and the published [AOSP Khronos interface UUID table](https://android.googlesource.com/platform/system/media/+/7a78981743646776bb96a80a45900e53d2cc6ab8/wilhelm/src/OpenSLES_IID.c).
They are public interface declarations, not a copied OpenSL implementation;
no upstream header or binary is vendored.

Exact NDK header Git blob IDs (and SHA-256 below): OpenSLES.h
`0cf5608d3262be17eb4abd73ba120fc9188ca652`, OpenSLES_Android.h
`2aef7f1de91bc80f65bd6110f0e2c5b34e3ea859`, OpenSLES_Platform.h
`5dc30066605e07d209f101408848d60f9038a047`.

Exact NDK header SHA-256:
- OpenSLES.h: 580dca493bdf75a0541ed18b7d05b9e087e1bf95fe5e8d52695584670de03e20
- OpenSLES_Android.h: 284ad1666c8951068a5d544ab842a4a47410aa2f3a5b9579ca4008e914bf92d7
- OpenSLES_Platform.h: 993bd76a087fd99e12205b9872c19567b0a17098f124ff71800bb1a3e5fef28a

For a compile-only independent LP64 layout check, download the exact headers
plus their small AndroidConfiguration/Metadata and jni.h includes from this
same commit into a private header folder, then run:

```sh
cc -std=c11 -Wall -Wextra -Werror -fsyntax-only -I "$header_dir" \
  tools/opensles-probe/src/check-ndk-layout.c
cargo test --locked --offline --manifest-path compat/opensles/Cargo.toml
```

The ARM64 dynamic fixture uses the pinned real Bionic loader/libc and CRT
from [Bionic provenance](../bionic-probe/README.md), not a stub NDK libc.
Only generated PCM and authored fixture binaries enter the network- and
mount-isolated child; no audio device, game data, microphone, home, or display
is bound. Run:

```sh
bash tools/opensles-probe/run-fixture.sh \
  "$qemu" "$glibc_sysroot" /lib/x86_64-linux-gnu/libLLVM.so.19.1 \
  "$rust_lld" "$rustc" "$bionic_fixture_root" "$new_output_dir"
```

The regression asserts exact three-second arithmetic-noise PCM (144,000 stereo frames,
not music or a recording), matching WAV and callback order in three runs;
NACK, stalled ACK, unsupported format, overflow and missing library controls.
It checks all 300 callbacks use one distinct pthread, pauses after the first
buffer, stops and clears at the midpoint, then races Destroy against the
last callback with another buffer pending. The callback page becomes
inaccessible after Destroy to catch late access. The host uses the same `AudioCapture` runtime decoder,
and an independent Python oracle checks every byte and WAV metadata. All
outputs are private scratch and generated, not committed.
