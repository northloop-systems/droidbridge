#![no_std]
use core::{ffi::c_void, ptr, sync::atomic::{AtomicU32,AtomicUsize,AtomicBool,Ordering::*}};
use ddb_fixture_jni::{self as abi, Env, Handle, NativeMethod, Vm};
use ddb_sl_abi::*;

extern "C" {
    static SL_IID_ENGINE: Iid;
    static SL_IID_PLAY: Iid;
    static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: Iid;
    fn slCreateEngine(out:*mut Object, options:u32, opts:*const EngineOption,
        interfaces:u32, ids:*const Iid, required:*const u32)->ResultCode;
    fn pthread_self()->usize;
}

const TOTAL: u32=6;
static SEED:AtomicU32=AtomicU32::new(0);
static ENGINE:AtomicUsize=AtomicUsize::new(0);
static MIX:AtomicUsize=AtomicUsize::new(0);
static PLAYER:AtomicUsize=AtomicUsize::new(0);
static PLAY:AtomicUsize=AtomicUsize::new(0);
static QUEUE:AtomicUsize=AtomicUsize::new(0);
static OWNER:AtomicUsize=AtomicUsize::new(0);
static WORKER:AtomicUsize=AtomicUsize::new(0);
static CALLS:AtomicU32=AtomicU32::new(0);
static FAILED:AtomicBool=AtomicBool::new(false);

fn packet(id:u32)->[i16;960] {
    let seed=SEED.load(Acquire) as i32;
    // Arithmetic test samples only, no music or third-party recording.
    core::array::from_fn(|j|{
        let i=(j/2) as i32;
        if j%2==0 {(((i*31+id as i32*17+seed)%257)-128) as i16*7}
        else {(((i*13+id as i32*23+seed)%251)-125) as i16*5}
    })
}

unsafe extern "C" fn consumed(queue:Queue,_:*mut c_void) {
    let tid=pthread_self();
    let previous=WORKER.swap(tid,AcqRel);
    let n=CALLS.load(Acquire)+1;
    let mut actual=QueueState::default();
    if tid==OWNER.load(Acquire) || (previous!=0 && previous!=tid) || n>TOTAL
        || ((**queue).get_state)(queue,&mut actual)!=SUCCESS || actual.index!=n {
        FAILED.store(true,Release); return;
    }
    if n+2<=TOTAL {
        let next=packet(n+2);
        if ((**queue).enqueue)(queue,next.as_ptr().cast(),MAX_PCM_BYTES as u32)!=SUCCESS {
            FAILED.store(true,Release); return;
        }
    }
    CALLS.store(n,Release);
}

macro_rules! check {($condition:expr,$code:expr)=>{if !($condition){return $code;}}}

unsafe extern "system" fn start(_: *mut Env,_:Handle,seed:i32)->i32 {
    check!(PLAYER.load(Acquire)==0,-1);
    OWNER.store(pthread_self(),Release);
    SEED.store(seed.max(0) as u32,Release);
    let mut object=ptr::null();
    check!(slCreateEngine(&mut object,0,ptr::null(),0,ptr::null(),ptr::null())==SUCCESS&&!object.is_null(),-2);
    check!(((**object).realize)(object,0)==SUCCESS,-3);
    let mut engine:Engine=ptr::null();
    check!(((**object).get_interface)(object,SL_IID_ENGINE,ptr::addr_of_mut!(engine).cast())==SUCCESS&&!engine.is_null(),-4);
    let mut mix=ptr::null();
    check!(((**engine).create_output_mix)(engine,&mut mix,0,ptr::null(),ptr::null())==SUCCESS&&!mix.is_null(),-5);
    check!(((**mix).realize)(mix,0)==SUCCESS,-6);
    let mut locator=QueueLocator{locator_type:ANDROID_SIMPLE_QUEUE,num_buffers:2};
    let mut format=STEREO_PCM16_48K;
    if seed<0 {format.samples_per_sec=44_100_000;}
    let mut output=OutputLocator{locator_type:OUTPUT_MIX,output_mix:mix};
    let mut source=DataSource{locator:ptr::addr_of_mut!(locator).cast(),format:ptr::addr_of_mut!(format).cast()};
    let mut sink=DataSink{locator:ptr::addr_of_mut!(output).cast(),format:ptr::null_mut()};
    let ids=[SL_IID_ANDROIDSIMPLEBUFFERQUEUE];
    let required=[1u32];
    let mut player=ptr::null();
    let rc=((**engine).create_audio_player)(engine,&mut player,&mut source,&mut sink,1,ids.as_ptr(),required.as_ptr());
    if seed<0 {
        ((**mix).destroy)(mix); ((**object).destroy)(object);
        return if rc==UNSUPPORTED && player.is_null(){-10}else{-11};
    }
    check!(rc==SUCCESS&&!player.is_null(),-7);
    check!(((**player).realize)(player,0)==SUCCESS,-8);
    let mut play:Play=ptr::null();
    let mut queue:Queue=ptr::null();
    check!(((**player).get_interface)(player,SL_IID_PLAY,ptr::addr_of_mut!(play).cast())==SUCCESS&&!play.is_null(),-9);
    check!(((**player).get_interface)(player,SL_IID_ANDROIDSIMPLEBUFFERQUEUE,ptr::addr_of_mut!(queue).cast())==SUCCESS&&!queue.is_null(),-12);
    ENGINE.store(object.expose_provenance(),Release);
    MIX.store(mix.expose_provenance(),Release);
    PLAYER.store(player.expose_provenance(),Release);
    PLAY.store(play.expose_provenance(),Release);
    QUEUE.store(queue.expose_provenance(),Release);
    check!(((**queue).register_callback)(queue,Some(consumed),ptr::null_mut())==SUCCESS,-13);
    for k in 1..=2 {
        let block=packet(k);
        check!(((**queue).enqueue)(queue,block.as_ptr().cast(),MAX_PCM_BYTES as u32)==SUCCESS,-14);
    }
    check!(((**play).set_play_state)(play,PLAYING)==SUCCESS,-15);
    0
}
unsafe extern "system" fn progress(_: *mut Env,_:Handle)->i32 {
    if FAILED.load(Acquire) {-1} else {CALLS.load(Acquire) as i32}
}
unsafe extern "system" fn stop(_: *mut Env,_:Handle)->i32 {
    let queue:Queue=ptr::with_exposed_provenance(QUEUE.load(Acquire));
    let play:Play=ptr::with_exposed_provenance(PLAY.load(Acquire));
    let player:Object=ptr::with_exposed_provenance(PLAYER.swap(0,AcqRel));
    let mix:Object=ptr::with_exposed_provenance(MIX.swap(0,AcqRel));
    let engine:Object=ptr::with_exposed_provenance(ENGINE.swap(0,AcqRel));
    check!(!queue.is_null()&&!play.is_null()&&!player.is_null()&&!mix.is_null()&&!engine.is_null(),-16);
    let mut actual=QueueState::default();
    let mut position=0;
    let detail = if FAILED.load(Acquire) || CALLS.load(Acquire)!=TOTAL {-17}
        else if WORKER.load(Acquire)==OWNER.load(Acquire) {-18}
        else if ((**queue).get_state)(queue,&mut actual)!=SUCCESS {-19}
        else if actual.count!=0 {-20}
        else if actual.index!=TOTAL {-21}
        else if ((**play).get_position)(play,&mut position)!=SUCCESS {-22}
        else if position!=TOTAL*10 { -(100+position as i32) }
        else {0};
    ((**player).destroy)(player);
    ((**mix).destroy)(mix);
    ((**engine).destroy)(engine);
    detail
}
#[no_mangle]
pub unsafe extern "system" fn JNI_OnLoad(vm:*mut Vm,_:Handle)->i32 {
    let Some(env)=abi::env_for(vm) else {return -1;};
    let Some(t)=abi::table(env) else {return -1;};
    let (Some(find),Some(register))=(t.find_class,t.register_natives) else {return -1;};
    let owner=find(env,c"dev/ddb/external/AudioBridge".as_ptr());
    if owner.is_null(){return -1;}
    let methods=[
        NativeMethod{name:c"start".as_ptr(),signature:c"(I)I".as_ptr(),function:start as Handle},
        NativeMethod{name:c"progress".as_ptr(),signature:c"()I".as_ptr(),function:progress as Handle},
        NativeMethod{name:c"stop".as_ptr(),signature:c"()I".as_ptr(),function:stop as Handle},
    ];
    if register(env,owner,methods.as_ptr(),methods.len() as i32)==0{abi::VERSION}else{-1}
}
