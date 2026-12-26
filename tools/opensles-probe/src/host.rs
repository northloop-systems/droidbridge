//! Regression driver using the same reusable decoder as the DDB session.
use ddb_opensles::{capture::AudioCapture, wire::*};
use std::{env,fs::OpenOptions,io::{self,Read,Write},process::{Child,Command,Stdio}};
const TEST_MAGIC:u32=0x54535431;
struct Peer(Child);
impl Drop for Peer {fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
fn exact<const N:usize>(r:&mut impl Read)->io::Result<[u8;N]>{let mut x=[0;N];r.read_exact(&mut x)?;Ok(x)}
fn check(ok:bool,msg:&str)->io::Result<()>{if ok{Ok(())}else{Err(io::Error::new(io::ErrorKind::InvalidData,msg))}}
fn main()->Result<(),Box<dyn std::error::Error>>{
 let args:Vec<_>=env::args_os().skip(1).collect();
 let [mode, receipt, wav, script, tail @ ..]=args.as_slice() else{return Err("host MODE RECEIPT WAV CHILD [args...]".into());};
 let stall=mode=="stall";
 let reject=mode=="reject"||stall;
 check(mode=="positive"||reject,"invalid driver mode")?;
 let mut peer=Peer(Command::new("bash").arg(script).args(tail).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?);
 let mut input=peer.0.stdin.take().ok_or("child input")?;
 let mut output=peer.0.stdout.take().ok_or("child output")?;
 input.write_all(b"P")?;
 let mut capture=AudioCapture::new(300*1920).map_err(|e|format!("{e:?}"))?;
 let mut trace=Vec::with_capacity(300*1960+20);
 for seq in 1..=300u32 {
    let magic=exact::<4>(&mut output)?;
    check(magic==AUDIO_MAGIC.to_le_bytes(),"expected audio multiplex discriminator")?;
    let bytes=exact::<16>(&mut output)?;
    let header=PacketHeader::decode(bytes);
    check(header.valid()&&header.index==seq,"invalid or out-of-sequence typed audio record")?;
    let mut payload=[0u8;MAX_PACKET_BYTES];
    let payload=&mut payload[..header.payload_size as usize];
    output.read_exact(payload)?;
    if reject {
        // Refuse the packet, then require actual guest worker IO_ERROR (exit22)
        // and no callback/test completion record. No capture or file output.
        if !stall {input.write_all(&NACK.to_le_bytes())?;}
        let mut extra=[0u8;1];
        check(output.read(&mut extra)?==0,"NACK produced a callback or extra PCM")?;
        check(peer.0.wait()?.code()==Some(22),"NACK did not fail the guest worker")?;
        println!("Host {mode:?} control: no callback or committed PCM, guest exited 22");
        return Ok(());
    }
    capture.accept_packet(header,payload).map_err(|e|format!("{e:?}"))?;
    trace.extend_from_slice(&magic);trace.extend_from_slice(&bytes);trace.extend_from_slice(payload);
    input.write_all(&ACK.to_le_bytes())?;
    // TEST frames belong to this authored regression only, not the production wire.
    let magic=exact::<4>(&mut output)?;
    let bytes=exact::<16>(&mut output)?;
    let witness=PacketHeader::decode(bytes);
    check(magic==TEST_MAGIC.to_le_bytes() && witness.tag==2 && witness.index==seq &&
          witness.count==u32::from(seq==1) && witness.payload_size==0,"callback did not observe consumed queue state")?;
    trace.extend_from_slice(&magic);trace.extend_from_slice(&bytes);
 }
 let magic=exact::<4>(&mut output)?;
 let bytes=exact::<16>(&mut output)?;
 let done=PacketHeader::decode(bytes);
 check(magic==TEST_MAGIC.to_le_bytes() && done==(PacketHeader{tag:3,index:300,count:0,payload_size:0}),"missing authored teardown witness")?;
 trace.extend_from_slice(&magic);trace.extend_from_slice(&bytes);
 drop(input);let mut extra=[0u8;1];
 check(output.read(&mut extra)?==0,"trailing audio fixture bytes")?;
 check(peer.0.wait()?.success(),"audio fixture did not complete")?;
 check(capture.frames()==144000&&capture.last_index()==300,"wrong authored PCM duration")?;
 OpenOptions::new().write(true).create_new(true).open(receipt)?.write_all(&trace)?;
 let mut wave=OpenOptions::new().write(true).create_new(true).open(wav)?;
 wave.write_all(&capture.wav_header())?;wave.write_all(capture.pcm())?;
 Ok(())
}
