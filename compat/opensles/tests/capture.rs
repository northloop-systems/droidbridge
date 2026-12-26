use ddb_opensles::{capture::*,wire::*};
#[test]
fn bounded_pcm_capture_accepts_only_ordered_complete_packets_and_is_atomic(){
 let mut c=AudioCapture::new(12).unwrap();
 let mut h=PacketHeader{tag:PCM_TAG,index:1,count:2,payload_size:8};
 assert_eq!(PacketHeader::decode(h.encode()),h);
 assert_eq!(c.accept_packet(h,&[0;7]),Err(AudioError::WrongSize));
 assert!(c.pcm().is_empty());
 h.count=3;
 assert_eq!(c.accept_packet(h,&[0;8]),Err(AudioError::InvalidHeader));
 h.count=2;
 c.accept_packet(h,&[5;8]).unwrap();
 assert_eq!(c.frames(),2);
 assert_eq!(c.last_index(),1);
 assert_eq!(c.accept_packet(h,&[1;8]),Err(AudioError::WrongSequence));
 h.index=2;
 assert_eq!(c.accept_packet(h,&[1;8]),Err(AudioError::Capacity));
 assert_eq!(c.pcm(),&[5;8]);
 h.count=1;h.payload_size=4;
 c.accept_packet(h,&[1;4]).unwrap();
 assert_eq!(c.frames(),3);
 assert_eq!(c.last_index(),2);
 let w=c.wav_header();
 assert_eq!(&w[..4],b"RIFF");
 assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()),48);
 assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()),48_000);
 assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()),12);
}
