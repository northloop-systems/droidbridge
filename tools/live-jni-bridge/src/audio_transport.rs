//! Typed, bounded audio demultiplexer for the same native session pipe as EGL/JNI.
use std::io::{self, Read, Write};
use ddb_opensles::{
    capture::AudioCapture,
    wire::{ACK, AUDIO_MAGIC, HEADER_BYTES, MAX_PACKET_BYTES, NACK, PacketHeader},
};

pub(super) struct AudioStream {
    capture: AudioCapture,
    reject_for_control: bool,
}

impl AudioStream {
    pub(super) fn capture(reject_for_control: bool) -> io::Result<Self> {
        let capture = AudioCapture::new(512 * MAX_PACKET_BYTES)
            .map_err(|_| io::Error::other("invalid private audio capture capacity"))?;
        Ok(Self { capture, reject_for_control })
    }

    fn receive(&mut self, input: &mut impl Read, replies: &mut impl Write) -> io::Result<()> {
        let mut bytes = [0u8; HEADER_BYTES];
        input.read_exact(&mut bytes)?;
        let header = PacketHeader::decode(bytes);
        if !header.valid() {
            replies.write_all(&NACK.to_le_bytes())?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid native audio packet header"));
        }
        let mut buffer = [0u8; MAX_PACKET_BYTES];
        let payload = &mut buffer[..header.payload_size as usize];
        input.read_exact(payload)?;
        if self.reject_for_control || self.capture.accept_packet(header, payload).is_err() {
            replies.write_all(&NACK.to_le_bytes())?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, "native audio packet not accepted"));
        }
        replies.write_all(&ACK.to_le_bytes())?;
        Ok(())
    }

    pub(super) fn frames(&self) -> usize { self.capture.frames() }
    pub(super) fn write_wav(&self, file: &mut impl Write) -> io::Result<()> {
        file.write_all(&self.capture.wav_header())?;
        file.write_all(self.capture.pcm())
    }
}

/// Read the first four bytes of the next non-audio record. Recognized audio
/// frames are consumed in-band and ACKed only after being accepted by the same
/// active session. Unknown non-audio records are left for the typed caller.
pub(super) fn next_record(
    input: &mut impl Read, replies: &mut impl Write, audio: Option<&mut AudioStream>, running: bool,
) -> io::Result<[u8;4]> {
    let mut audio = audio;
    for _ in 0..=512 {
        let mut word = [0; 4];
        input.read_exact(&mut word)?;
        if word != AUDIO_MAGIC.to_le_bytes() { return Ok(word); }
        if !running || audio.is_none() {
            replies.write_all(&NACK.to_le_bytes())?;
            return Err(io::Error::new(io::ErrorKind::InvalidData, "native audio is not available for this lifecycle phase"));
        }
        audio.as_deref_mut().expect("checked audio sink").receive(input, replies)?;
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "too many audio packets before a session record"))
}

/// Dedicated installed audio pipe: no JNI or graphics record can be consumed
/// accidentally. Runs concurrently with managed execution; only the final
/// complete stream with explicit END and EOF is eligible for publication.
pub(super) fn capture_installed(mut input: impl Read, mut replies: impl Write) -> io::Result<AudioStream> {
    use ddb_opensles::wire::{AUDIO_START, AUDIO_END};
    let mut capture = AudioStream::capture(false)?;
    let mut word = [0; 4];
    input.read_exact(&mut word)?;
    if word != AUDIO_START.to_le_bytes() {
        replies.write_all(&NACK.to_le_bytes())?;
        return Err(io::Error::other("installed native audio startup rejected"));
    }
    replies.write_all(&ACK.to_le_bytes())?;
    for count in 0..=512 {
        input.read_exact(&mut word)?;
        if word == AUDIO_END.to_le_bytes() && count > 0 {
            replies.write_all(&ACK.to_le_bytes())?;
            let mut extra = [0; 1];
            if input.read(&mut extra)? != 0 { return Err(io::Error::other("audio data after terminal receipt")); }
            return Ok(capture);
        }
        if word != AUDIO_MAGIC.to_le_bytes() || count == 512 {
            replies.write_all(&NACK.to_le_bytes())?;
            return Err(io::Error::other("installed native audio packet/lifecycle limit"));
        }
        capture.receive(&mut input, &mut replies)?;
    }
    unreachable!()
}
