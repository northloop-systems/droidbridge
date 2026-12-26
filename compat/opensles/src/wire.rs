//! Runtime audio multiplex format. All words are little-endian.
//! The fixed AUDIO discriminator precedes the 16-byte packet header.
pub const AUDIO_MAGIC: u32 = 0x41554431;
pub const AUDIO_START: u32 = 0x41555331;
pub const AUDIO_END: u32 = 0x41554531;
pub const PCM_TAG: u32 = 1;
pub const ACK: u32 = 1;
pub const NACK: u32 = 0;
pub const HEADER_BYTES: usize = 16;
pub const MAX_PACKET_BYTES: usize = 1920;
pub const FRAME_BYTES: usize = 4;
pub const RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PacketHeader {
    pub tag: u32,
    pub index: u32,
    /// Number of stereo PCM frames, not queued buffer count.
    pub count: u32,
    pub payload_size: u32,
}
impl PacketHeader {
    pub fn encode(self)->[u8;HEADER_BYTES] {
        let [a,b,c,d]=[self.tag.to_le_bytes(),self.index.to_le_bytes(),self.count.to_le_bytes(),self.payload_size.to_le_bytes()];
        [a[0],a[1],a[2],a[3],b[0],b[1],b[2],b[3],c[0],c[1],c[2],c[3],d[0],d[1],d[2],d[3]]
    }
    pub fn decode(bytes:[u8;HEADER_BYTES])->Self {
        let [a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p]=bytes;
        Self {tag:u32::from_le_bytes([a,b,c,d]),index:u32::from_le_bytes([e,f,g,h]),
              count:u32::from_le_bytes([i,j,k,l]),payload_size:u32::from_le_bytes([m,n,o,p])}
    }
    /// The caller must check this before obtaining the payload.
    pub fn valid(self)->bool {
        self.tag==PCM_TAG && self.index!=0 && self.count!=0 &&
        self.count.checked_mul(FRAME_BYTES as u32)==Some(self.payload_size) &&
        (self.payload_size as usize)<=MAX_PACKET_BYTES
    }
}
