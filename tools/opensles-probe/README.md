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
- The runtime calls private `ddb_sl_service_tick()` at a safe point: one
  packet is forwarded only when PLAYING and a callback is registered.
  PRECONDITIONS means idle/no supported work; IO_ERROR means transport
  failed. Host ACK arrives before queue consumption/index update and before
  the actual guest callback. Pause retains queued buffers; resume makes
  them eligible for subsequent ticks; stop resets position; Clear discards
  pending buffers without callbacks and resets queue index. Destroy drops
  objects/pending data in the guest. A process-wide transport sequence
  remains monotonic across Clear and engine destruction; it is distinct
  from the Android queue index.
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

This is a deterministic runtime-owned service tick, not Android's asynchronous
real-time callback scheduler. Buffers are copied and bounded; no generic
mixing, resampling, recording, effects, audio-device selection, audio timing,
OpenSL thread semantics or arbitrary library/game compatibility is claimed.
An actual production session loop must schedule ticks on the supported guest
thread. This fixture requires a single serialized guest thread; concurrent
OpenSL calls and asynchronous callbacks are unsupported. Within a callback,
only queue-state queries and enqueue are permitted; do not call Destroy
(the void method cannot report a refusal and does not destroy while pumping),
Clear, SetPlayState or recursively service the queue. Keep the callback context
and all required objects alive until the service tick returns. A transport
IO_ERROR is terminal for the session: stop and discard the candidate host
capture, never retry over an ambiguous partial/acknowledged stream. No
caller-owned guest pointers are sent to the host.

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

The regression asserts exact 20 ms arithmetic-noise PCM (960 stereo frames,
not music or a recording), matching WAV and callback order in three runs;
NACK, unsupported format, overflow, missing shared library, pause/clear and
lifecycle controls. The host uses the same `AudioCapture` runtime decoder,
and an independent Python oracle checks every byte and WAV metadata. All
outputs are private scratch and generated, not committed.
