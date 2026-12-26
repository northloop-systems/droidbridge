#![no_std]
//! Bounded OpenSL ES fixture implementation. Not a general player or hardware backend.
//! Caller-owned ABI pointers must be valid for the operation, as in the native API.
//! No recording, real-time thread, audio playback, device or external data access.

pub mod abi;
pub mod wire;
#[cfg(feature = "host")] extern crate alloc;
#[cfg(feature = "host")] pub mod capture;
use abi::*;
use wire::{AUDIO_MAGIC, ACK, PacketHeader, PCM_TAG};
use core::{cell::UnsafeCell, ffi::c_void, ptr};

#[repr(transparent)]
pub struct ImmutablePtr<T>(*const T);
// These immutable slots only reference process-lifetime static descriptors.
unsafe impl<T: Sync> Sync for ImmutablePtr<T> {}
static ENGINE_UUID: InterfaceId = ENGINE_ID;
static PLAY_UUID: InterfaceId = PLAY_ID;
static QUEUE_UUID: InterfaceId = QUEUE_ID;
#[no_mangle] pub static SL_IID_ENGINE: ImmutablePtr<InterfaceId> = ImmutablePtr(&ENGINE_UUID);
#[no_mangle] pub static SL_IID_PLAY: ImmutablePtr<InterfaceId> = ImmutablePtr(&PLAY_UUID);
#[no_mangle] pub static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: ImmutablePtr<InterfaceId> = ImmutablePtr(&QUEUE_UUID);

const ABSENT: u32 = 0;
const ENGINE_OBJECT: usize = 0;
const MIX_OBJECT: usize = 1;
const PLAYER_OBJECT: usize = 2;
#[derive(Clone, Copy)]
struct Packet { size: usize, bytes: [u8; MAX_PCM_BYTES] }
impl Packet { const EMPTY: Self = Self {size: 0, bytes: [0; MAX_PCM_BYTES]}; }
struct State {
    objects: [u32; 3], play: u32, capacity: usize, head: usize, count: usize, index: u32,
    consumed_frames: u32, sequence:u32, packets: [Packet; MAX_BUFFERS],
    callback: Option<BufferCallback>, context: *mut c_void,
    #[cfg(installed_audio)] admitted: bool,
    worker: usize, epoch: u64, busy: bool, failed: bool, waiters: usize, joining: bool,
}
impl State {
    const fn new()->Self {
        Self { objects: [ABSENT; 3], play: STOPPED, capacity: 0, head:0, count:0, index:0,
            consumed_frames:0, sequence:0, packets:[Packet::EMPTY; MAX_BUFFERS], callback:None,
            context:ptr::null_mut(), #[cfg(installed_audio)] admitted:false, worker:0, epoch:0, busy:false, failed:false, waiters:0, joining:false }
    }
    fn clear(&mut self) {
        self.epoch=self.epoch.wrapping_add(1);
        self.head=0; self.count=0; self.index=0; self.packets=[Packet::EMPTY; MAX_BUFFERS];
    }
    fn drop_player(&mut self) {
        self.clear(); self.objects[PLAYER_OBJECT]=ABSENT; self.play=STOPPED; self.capacity=0;
        self.consumed_frames=0; self.callback=None; self.context=ptr::null_mut();
    }
}
mod worker;
use worker::with_state;

static OBJECT_TABLE:ObjectVtable=ObjectVtable {
    realize,get_state,get_interface,destroy,resume:None,register_callback:None,abort_async:None,
    set_priority:None,get_priority:None,set_loss_of_control:None,
};
static ENGINE_TABLE:EngineVtable=EngineVtable {
    create_audio_player,create_output_mix,create_led:None,create_vibra:None,create_recorder:None,
    create_midi:None,create_listener:None,create_3dgroup:None,create_metadata:None,create_extension:None,
    query_num_interfaces:None,query_interfaces:None,query_num_extensions:None,query_extension:None,
    is_extension_supported:None,
};
static PLAY_TABLE:PlayVtable=PlayVtable {
    set_play_state,get_play_state,get_position,get_duration,register_callback:None,set_mask:None,
    get_mask:None,set_marker:None,clear_marker:None,get_marker:None,set_period:None,get_period:None,
};
static QUEUE_TABLE:QueueVtable=QueueVtable { enqueue,clear,get_state:queue_state,register_callback };
static ENGINE_OBJ:ImmutablePtr<ObjectVtable>=ImmutablePtr(&OBJECT_TABLE);
static MIX_OBJ:ImmutablePtr<ObjectVtable>=ImmutablePtr(&OBJECT_TABLE);
static PLAYER_OBJ:ImmutablePtr<ObjectVtable>=ImmutablePtr(&OBJECT_TABLE);
static ENGINE_ITF:ImmutablePtr<EngineVtable>=ImmutablePtr(&ENGINE_TABLE);
static PLAY_ITF:ImmutablePtr<PlayVtable>=ImmutablePtr(&PLAY_TABLE);
static QUEUE_ITF:ImmutablePtr<QueueVtable>=ImmutablePtr(&QUEUE_TABLE);
fn engine_object()->Object { ptr::addr_of!(ENGINE_OBJ.0) }
fn mix_object()->Object { ptr::addr_of!(MIX_OBJ.0) }
fn player_object()->Object { ptr::addr_of!(PLAYER_OBJ.0) }
fn engine_itf()->Engine { ptr::addr_of!(ENGINE_ITF.0) }
fn play_itf()->Play { ptr::addr_of!(PLAY_ITF.0) }
fn queue_itf()->Queue { ptr::addr_of!(QUEUE_ITF.0) }
fn object_index(object:Object)->Option<usize> {
    [engine_object(),mix_object(),player_object()].iter().position(|&p| p==object)
}
fn player_ready(s:&State)->bool { s.objects[PLAYER_OBJECT]==REALIZED }

#[no_mangle]
pub unsafe extern "C" fn slCreateEngine(out:*mut Object, options:u32, _opts:*const EngineOption,
    interfaces:u32, _ids:*const Iid, _required:*const u32)->ResultCode
{
    if out.is_null(){return INVALID;}
    out.write(ptr::null());
    if options!=0 || interfaces!=0 {return UNSUPPORTED;}
    with_state(|s|{
        #[cfg(installed_audio)]
        if !s.admitted { return PRECONDITIONS; }
        if s.worker!=0 || s.objects[ENGINE_OBJECT]!=ABSENT {return PRECONDITIONS;}
        s.objects[ENGINE_OBJECT]=UNREALIZED;
        out.write(engine_object()); SUCCESS
    })
}
unsafe extern "C" fn realize(object:Object, asynchronous:u32)->ResultCode {
    let Some(i)=object_index(object) else {return INVALID;};
    if asynchronous!=0 {return UNSUPPORTED;}
    with_state(|s|{
        if s.objects[i]!=UNREALIZED || (i>0 && s.objects[i-1]!=REALIZED){return PRECONDITIONS;}
        s.objects[i]=REALIZED; SUCCESS
    })
}
unsafe extern "C" fn get_state(object:Object,out:*mut u32)->ResultCode {
    let Some(i)=object_index(object) else {return INVALID;};
    if out.is_null(){return INVALID;}
    with_state(|s|{
        if s.objects[i]==ABSENT {return PRECONDITIONS;}
        out.write(s.objects[i]); SUCCESS
    })
}
unsafe extern "C" fn get_interface(object:Object,id:Iid,out:*mut c_void)->ResultCode {
    let Some(i)=object_index(object) else {return INVALID;};
    if out.is_null()||id.is_null(){return INVALID;}
    let output=out.cast::<*const c_void>();
    output.write(ptr::null());
    let id=*id;
    with_state(|s|{
        if s.objects[i]!=REALIZED {return PRECONDITIONS;}
        let selected=match (i,id) {
            (ENGINE_OBJECT, ENGINE_ID)=>engine_itf().cast(),
            (PLAYER_OBJECT, PLAY_ID)=>play_itf().cast(),
            (PLAYER_OBJECT, QUEUE_ID)=>queue_itf().cast(),
            _=>return UNSUPPORTED,
        };
        output.write(selected); SUCCESS
    })
}
unsafe extern "C" fn destroy(object:Object) {
    let Some(i)=object_index(object) else {return;};
    worker::destroy(i);
}
unsafe extern "C" fn create_output_mix(engine:Engine,out:*mut Object,interfaces:u32,
    _ids:*const Iid,_required:*const u32)->ResultCode
{
    if out.is_null(){return INVALID;}
    out.write(ptr::null());
    if engine!=engine_itf(){return INVALID;}
    if interfaces!=0 {return UNSUPPORTED;}
    with_state(|s|{
        if s.objects[ENGINE_OBJECT]!=REALIZED || s.objects[MIX_OBJECT]!=ABSENT {return PRECONDITIONS;}
        s.objects[MIX_OBJECT]=UNREALIZED; out.write(mix_object()); SUCCESS
    })
}
unsafe extern "C" fn create_audio_player(engine:Engine,out:*mut Object,source:*mut DataSource,
    sink:*mut DataSink,interfaces:u32,ids:*const Iid,required:*const u32)->ResultCode
{
    if out.is_null(){return INVALID;}
    out.write(ptr::null());
    if engine!=engine_itf() || source.is_null() || sink.is_null() || ids.is_null() || required.is_null() {return INVALID;}
    // Only the single requested required Android simple buffer queue interface.
    if interfaces!=1 || (*required)!=1 || (*ids).is_null() || **ids!=QUEUE_ID {return UNSUPPORTED;}
    let src=&*source; let snk=&*sink;
    if src.locator.is_null() || src.format.is_null() || snk.locator.is_null() || !snk.format.is_null() {return INVALID;}
    if *src.locator.cast::<u32>()!=ANDROID_SIMPLE_QUEUE || *src.format.cast::<u32>()!=PCM ||
       *snk.locator.cast::<u32>()!=OUTPUT_MIX {return UNSUPPORTED;}
    let n=(*src.locator.cast::<QueueLocator>()).num_buffers as usize;
    let format=*src.format.cast::<PcmFormat>();
    if format!=STEREO_PCM16_48K || !(1..=MAX_BUFFERS).contains(&n) {return UNSUPPORTED;}
    if (*snk.locator.cast::<OutputLocator>()).output_mix!=mix_object() {return INVALID;}
    with_state(|s|{
        if s.objects[ENGINE_OBJECT]!=REALIZED || s.objects[MIX_OBJECT]!=REALIZED ||
           s.worker!=0 || s.objects[PLAYER_OBJECT]!=ABSENT {return PRECONDITIONS;}
        if s.failed || !worker::start(s) {return IO_ERROR;}
        s.drop_player(); s.capacity=n; s.objects[PLAYER_OBJECT]=UNREALIZED;
        out.write(player_object()); SUCCESS
    })
}
unsafe extern "C" fn set_play_state(play:Play,value:u32)->ResultCode {
    if play!=play_itf() || ![STOPPED,PAUSED,PLAYING].contains(&value){return INVALID;}
    worker::control(|s|{
        if !player_ready(s) {return PRECONDITIONS;}
        if s.failed && value==PLAYING {return IO_ERROR;}
        // Reasserting PLAYING must not restart the head buffer's timer.
        if s.play!=value {s.epoch=s.epoch.wrapping_add(1);}
        s.play=value;
        if value==STOPPED {s.consumed_frames=0;}
        SUCCESS
    })
}
unsafe extern "C" fn get_play_state(play:Play,out:*mut u32)->ResultCode {
    if play!=play_itf()||out.is_null(){return INVALID;}
    with_state(|s|{if !player_ready(s){return PRECONDITIONS;} out.write(s.play); SUCCESS})
}
unsafe extern "C" fn get_duration(play:Play,out:*mut u32)->ResultCode {
    if play!=play_itf()||out.is_null(){return INVALID;}
    with_state(|s|{if !player_ready(s){return PRECONDITIONS;} out.write(u32::MAX); SUCCESS})
}
unsafe extern "C" fn get_position(play:Play,out:*mut u32)->ResultCode {
    if play!=play_itf()||out.is_null(){return INVALID;}
    with_state(|s|{if !player_ready(s){return PRECONDITIONS;} out.write(s.consumed_frames/48); SUCCESS})
}
unsafe extern "C" fn enqueue(queue:Queue,data:*const c_void,size:u32)->ResultCode {
    let size=size as usize;
    if queue!=queue_itf()||data.is_null()||size==0||size>MAX_PCM_BYTES||size%4!=0{return INVALID;}
    with_state(|s|{
        if !player_ready(s){return PRECONDITIONS;}
        if s.failed {return IO_ERROR;}
        if s.count>=s.capacity {return BUFFER_INSUFFICIENT;}
        let tail=(s.head+s.count)%MAX_BUFFERS;
        let p=&mut s.packets[tail]; p.size=size;
        ptr::copy_nonoverlapping(data.cast::<u8>(),p.bytes.as_mut_ptr(),size);
        s.count+=1; SUCCESS
    })
}
unsafe extern "C" fn clear(queue:Queue)->ResultCode {
    if queue!=queue_itf(){return INVALID;}
    worker::control(|s|{
        if !player_ready(s){return PRECONDITIONS;}
        s.clear(); SUCCESS
    })
}
unsafe extern "C" fn queue_state(queue:Queue,out:*mut QueueState)->ResultCode {
    if queue!=queue_itf()||out.is_null(){return INVALID;}
    with_state(|s|{
        if !player_ready(s){return PRECONDITIONS;}
        out.write(QueueState{count:s.count as u32,index:s.index}); SUCCESS
    })
}
unsafe extern "C" fn register_callback(queue:Queue,callback:Option<BufferCallback>,context:*mut c_void)->ResultCode {
    if queue!=queue_itf(){return INVALID;}
    worker::control(|s|{
        if !player_ready(s)||s.play!=STOPPED{return PRECONDITIONS;}
        s.callback=callback;s.context=context;SUCCESS
    })
}
extern "C" { fn write(fd:i32,data:*const c_void,count:usize)->isize; fn read(fd:i32,data:*mut c_void,count:usize)->isize; }
// The session uses pipes with one outstanding audio transaction. Bound each
// wait even if the peer stays alive without reading or acknowledging.
#[repr(C)]
struct PollFd { fd:i32, events:i16, revents:i16 }
fn ready(fd:i32,events:i16)->bool {
    extern "C" { fn poll(fds:*mut PollFd,count:usize,timeout:i32)->i32; }
    let mut p=PollFd{fd,events,revents:0};
    unsafe { poll(&mut p,1,1000)==1 && p.revents & events!=0 }
}
#[cfg(all(installed_audio, not(installed_combined)))]
const OUT_FD: i32 = 3;
#[cfg(all(installed_audio, not(installed_combined)))]
const IN_FD: i32 = 4;
#[cfg(all(installed_audio, installed_combined))]
const OUT_FD: i32 = 5;
#[cfg(all(installed_audio, installed_combined))]
const IN_FD: i32 = 6;
#[cfg(not(installed_audio))]
const OUT_FD: i32 = 1;
#[cfg(not(installed_audio))]
const IN_FD: i32 = 0;

#[cfg(installed_audio)]
#[no_mangle]
pub extern "C" fn ddb_installed_audio_start() -> i32 {
    if with_state(|s| {
        if s.admitted || s.failed || s.sequence != 0 { return PRECONDITIONS; }
        s.admitted = true;
        SUCCESS
    }) != SUCCESS { return -1; }
    if write_all(&wire::AUDIO_START.to_le_bytes()) && acknowledge() { return 0; }
    with_state(|s| { s.admitted = false; s.failed = true; SUCCESS });
    -1
}

#[cfg(installed_audio)]
#[no_mangle]
pub extern "C" fn ddb_installed_audio_finish() -> i32 {
    if with_state(|s| {
        // Never report success while an application owns a live object or
        // worker. Destroy waits for every callback and transport transaction.
        if !s.admitted || s.failed || s.sequence == 0 || s.worker != 0 || s.busy
            || s.joining || s.objects != [ABSENT; 3] { return PRECONDITIONS; }
        s.admitted = false;
        SUCCESS
    }) != SUCCESS { return -1; }
    if write_all(&wire::AUDIO_END.to_le_bytes()) && acknowledge() { return 0; }
    with_state(|s| { s.failed = true; SUCCESS });
    -1
}

fn write_all(mut bytes:&[u8])->bool {
    while !bytes.is_empty(){
        if !ready(OUT_FD,4){return false;}
        let n=unsafe{write(OUT_FD,bytes.as_ptr().cast(),bytes.len())};
        if n<=0{return false;} let Some(rest)=bytes.get(n as usize..) else{return false;}; bytes=rest;
    }
    true
}
fn acknowledge()->bool {
    let mut word=[0u8;4];
    let mut rest=&mut word[..];
    while !rest.is_empty() {
        if !ready(IN_FD,1){return false;}
        let n=unsafe{read(IN_FD,rest.as_mut_ptr().cast(),rest.len())};
        if n<=0{return false;}
        let Some(next)=rest.get_mut(n as usize..) else{return false;};
        rest=next;
    }
    u32::from_le_bytes(word)==ACK
}
