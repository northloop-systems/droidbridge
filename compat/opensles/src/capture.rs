//! Reusable session-side bounded PCM decoder. No device access or output by itself.
use alloc::vec::Vec;
use crate::wire::*;

pub const MAX_SESSION_CAPTURE_BYTES: usize = 8 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioError { InvalidLimit, InvalidHeader, WrongSequence, WrongSize, Capacity, Allocation }
pub struct AudioCapture { pcm:Vec<u8>, limit:usize, last:u32 }
impl AudioCapture {
    pub fn new(limit:usize)->Result<Self,AudioError> {
        if limit==0 || limit>MAX_SESSION_CAPTURE_BYTES || limit%FRAME_BYTES!=0{return Err(AudioError::InvalidLimit);}
        Ok(Self{pcm:Vec::new(),limit,last:0})
    }
    /// Call only with complete, already bounded packet bytes. On failure the
    /// prior captured data and sequence are unchanged. The transport must
    /// return ACK only on Ok; failed sessions must discard the candidate.
    pub fn accept_packet(&mut self,header:PacketHeader,payload:&[u8])->Result<(),AudioError> {
        if !header.valid(){return Err(AudioError::InvalidHeader);}
        if self.last.checked_add(1)!=Some(header.index){return Err(AudioError::WrongSequence);}
        if payload.len()!=header.payload_size as usize{return Err(AudioError::WrongSize);}
        let size=self.pcm.len().checked_add(payload.len()).ok_or(AudioError::Capacity)?;
        if size>self.limit{return Err(AudioError::Capacity);}
        self.pcm.try_reserve_exact(payload.len()).map_err(|_|AudioError::Allocation)?;
        self.pcm.extend_from_slice(payload);
        self.last=header.index;
        Ok(())
    }
    pub fn pcm(&self)->&[u8]{&self.pcm}
    pub fn last_index(&self)->u32{self.last}
    pub fn frames(&self)->usize{self.pcm.len()/FRAME_BYTES}
    /// Canonical 44-byte little-endian PCM WAV header; the caller can append
    /// pcm() and publish only after the entire runtime session succeeds.
    pub fn wav_header(&self)->[u8;44] {
        let mut h=[0u8;44];
        let size=self.pcm.len() as u32;
        h[..4].copy_from_slice(b"RIFF");
        h[4..8].copy_from_slice(&(36+size).to_le_bytes());
        h[8..16].copy_from_slice(b"WAVEfmt ");
        h[16..20].copy_from_slice(&16u32.to_le_bytes());
        h[20..22].copy_from_slice(&1u16.to_le_bytes());
        h[22..24].copy_from_slice(&2u16.to_le_bytes());
        h[24..28].copy_from_slice(&RATE.to_le_bytes());
        h[28..32].copy_from_slice(&(RATE*4).to_le_bytes());
        h[32..34].copy_from_slice(&4u16.to_le_bytes());
        h[34..36].copy_from_slice(&16u16.to_le_bytes());
        h[36..40].copy_from_slice(b"data");
        h[40..44].copy_from_slice(&size.to_le_bytes());
        h
    }
}
