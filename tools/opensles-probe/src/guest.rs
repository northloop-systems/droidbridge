#![no_std]

use core::{ffi::c_void, ptr};
#[cfg(not(authored_session))] use core::panic::PanicInfo;
use ddb_sl_abi::*;

extern "C" {
    static SL_IID_ENGINE: Iid;
    static SL_IID_PLAY: Iid;
    static SL_IID_ANDROIDSIMPLEBUFFERQUEUE: Iid;
    fn slCreateEngine(out:*mut Object,options:u32,opts:*const EngineOption,
        interfaces:u32,ids:*const Iid,required:*const u32)->ResultCode;
    fn mmap(addr:*mut c_void,size:usize,prot:i32,flags:i32,fd:i32,offset:i64)->*mut c_void;
    fn mprotect(addr:*mut c_void,size:usize,prot:i32)->i32;
    fn munmap(addr:*mut c_void,size:usize)->i32;
    fn pthread_self()->usize;
    fn usleep(us:u32)->i32;
    #[cfg(not(authored_session))] fn read(fd:i32,buffer:*mut u8,count:usize)->isize;
    fn write(fd:i32,buffer:*const u8,count:usize)->isize;
    #[cfg(not(authored_session))] fn abort()->!;
}
#[cfg(not(authored_session))]
#[panic_handler] fn panic(_: &PanicInfo<'_>)->!{unsafe{abort()}}
#[cfg(not(authored_session))]
#[no_mangle] pub extern "C" fn rust_eh_personality()->!{unsafe{abort()}}

fn emit(tag:u32,index:u32,count:u32)->bool {
    let words=[0x54535431u32,tag,index,count,0];
    let bytes:[u8;20]=core::array::from_fn(|i|words[i/4].to_le_bytes()[i%4]);
    let mut pos=0;
    while pos<bytes.len(){
        let n=unsafe{write(1,bytes[pos..].as_ptr(),bytes.len()-pos)};
        if n<=0||n as usize>bytes.len()-pos{return false;} pos+=n as usize;
    }
    true
}
use core::sync::atomic::{AtomicU32,AtomicUsize,AtomicBool,Ordering::*};
struct Witness {
    calls:AtomicU32, worker:AtomicUsize, exited:AtomicBool,
    owner:usize, play:Play, total:u32, test_receipts:bool,
}
unsafe extern "C" fn consumed(queue:Queue,context:*mut c_void){
    let w=&*context.cast::<Witness>();
    let tid=pthread_self();
    let prior=w.worker.swap(tid,AcqRel);
    let mut state=QueueState::default();
    let n=w.calls.load(Acquire)+1;
    if tid==w.owner || (prior!=0 && prior!=tid) ||
        ((**queue).get_state)(queue,&mut state)!=SUCCESS || state.index!=if n>150 {n-150}else{n} ||
        state.count!=u32::from(n==1) ||
        (w.test_receipts && !emit(2,n,state.count)) {return;}
    if n==1 && ((**w.play).set_play_state)(w.play,PAUSED)!=SUCCESS {return;}
    if n==150 {
        let discard=packet(0);
        if ((**queue).enqueue)(queue,discard.as_ptr().cast(),MAX_PCM_BYTES as u32)!=SUCCESS ||
            ((**w.play).set_play_state)(w.play,STOPPED)!=SUCCESS {return;}
    } else if n>=2 && n<w.total {
        let next=packet((n+1) as i32);
        if ((**queue).enqueue)(queue,next.as_ptr().cast(),MAX_PCM_BYTES as u32)!=SUCCESS {return;}
    }
    w.calls.store(n,Release);
    if n==w.total {
        // Keep the callback in flight until the app invalidates the player.
        for _ in 0..2000 {
            if ((**queue).get_state)(queue,&mut state)==PRECONDITIONS {
                w.exited.store(true,Release);
                return;
            }
            usleep(1000);
        }
    }
}
fn packet(id:i32)->[i16;960] {
    core::array::from_fn(|j|{
        // Deterministic low amplitude arithmetic noise, not music or a recording.
        let i=(j/2) as i32;
        if j%2==0 {(((i*73+id*101)%257)-128) as i16*13}
        else {(((i*29+id*47)%251)-125) as i16*11}
    })
}
macro_rules! check {($cond:expr,$code:expr)=>{if !($cond){return $code;}}}
unsafe fn run(mode:u8,test_receipts:bool)->i32 {
    let mut eng_obj=ptr::null();
    // Actual exported interface IDs must have the pinned NDK/AOSP values.
    check!(!SL_IID_ENGINE.is_null()&&*SL_IID_ENGINE==ENGINE_ID&&
        !SL_IID_PLAY.is_null()&&*SL_IID_PLAY==PLAY_ID&&
        !SL_IID_ANDROIDSIMPLEBUFFERQUEUE.is_null()&&*SL_IID_ANDROIDSIMPLEBUFFERQUEUE==QUEUE_ID,2);
    check!(slCreateEngine(&mut eng_obj,0,ptr::null(),0,ptr::null(),ptr::null())==SUCCESS&&!eng_obj.is_null(),3);
    let mut st=0;
    check!(((**eng_obj).get_state)(eng_obj,&mut st)==SUCCESS&&st==UNREALIZED,4);
    check!(((**eng_obj).realize)(eng_obj,0)==SUCCESS,5);
    let mut engine:Engine=ptr::null();
    check!(((**eng_obj).get_interface)(eng_obj,SL_IID_ENGINE,ptr::addr_of_mut!(engine).cast())==SUCCESS&&!engine.is_null(),6);
    // Use a distinct by-value copy of the interface UUID to verify proper value identity.
    let independent_id=ENGINE_ID;
    let mut engine2:Engine=ptr::null();
    check!(((**eng_obj).get_interface)(eng_obj,&independent_id,ptr::addr_of_mut!(engine2).cast())==SUCCESS&&engine2==engine,7);
    let mut mix=ptr::null();
    check!(((**engine).create_output_mix)(engine,&mut mix,0,ptr::null(),ptr::null())==SUCCESS&&!mix.is_null()&&mix!=eng_obj,8);
    check!(((**mix).realize)(mix,0)==SUCCESS,9);
    let mut loc=QueueLocator{locator_type:ANDROID_SIMPLE_QUEUE,num_buffers:2};
    let mut format=STEREO_PCM16_48K;
    if mode==b'F'{format.samples_per_sec=44_100_000;}
    let mut output=OutputLocator{locator_type:OUTPUT_MIX,output_mix:mix};
    let mut src=DataSource{locator:ptr::addr_of_mut!(loc).cast(),format:ptr::addr_of_mut!(format).cast()};
    let mut snk=DataSink{locator:ptr::addr_of_mut!(output).cast(),format:ptr::null_mut()};
    let ids=[SL_IID_ANDROIDSIMPLEBUFFERQUEUE];let required=[1u32];
    let mut player=ptr::null();
    let res=((**engine).create_audio_player)(engine,&mut player,&mut src,&mut snk,1,ids.as_ptr(),required.as_ptr());
    if mode==b'F'{
        check!(res==UNSUPPORTED&&player.is_null(),10);
        ((**mix).destroy)(mix);((**eng_obj).destroy)(eng_obj);
        return 31; // unsupported PCM, expected negative, never emit
    }
    check!(res==SUCCESS&&!player.is_null()&&player!=mix&&player!=eng_obj,11);
    check!(((**player).realize)(player,0)==SUCCESS,12);
    let mut play:Play=ptr::null(); let mut queue:Queue=ptr::null();
    check!(((**player).get_interface)(player,SL_IID_PLAY,ptr::addr_of_mut!(play).cast())==SUCCESS&&!play.is_null(),13);
    check!(((**player).get_interface)(player,SL_IID_ANDROIDSIMPLEBUFFERQUEUE,ptr::addr_of_mut!(queue).cast())==SUCCESS&&!queue.is_null(),14);
    let total=300;
    // Give callback data a private page that becomes inaccessible immediately
    // after Destroy. A late callback will fault even if its old data survives.
    let page=mmap(ptr::null_mut(),4096,3,0x22,-1,0);
    check!(page as isize != -1,41);
    page.cast::<Witness>().write(Witness{calls:AtomicU32::new(0),worker:AtomicUsize::new(0),exited:AtomicBool::new(false),
        owner:pthread_self(),play,total,test_receipts});
    let witness=&*page.cast::<Witness>();
    check!(((**queue).register_callback)(queue,Some(consumed),page)==SUCCESS,15);
    let discard=packet(0);let a=packet(1);let b=packet(2);
    let enqueue=|p:&[i16;960]|((**queue).enqueue)(queue,p.as_ptr().cast(),MAX_PCM_BYTES as u32);
    let mut qs=QueueState::default();
    let state=|st:&mut QueueState|((**queue).get_state)(queue,st)==SUCCESS;
    check!(enqueue(&discard)==SUCCESS&&state(&mut qs)&&qs==(QueueState{count:1,index:0}),16);
    check!(witness.calls.load(Acquire)==0,17);
    check!(((**queue).clear)(queue)==SUCCESS&&state(&mut qs)&&qs==(QueueState{count:0,index:0}),18);
    check!(((**play).set_play_state)(play,PAUSED)==SUCCESS&&enqueue(&discard)==SUCCESS,38);
    check!(((**play).set_play_state)(play,STOPPED)==SUCCESS&&((**play).get_position)(play,&mut st)==SUCCESS&&st==0,39);
    check!(((**queue).clear)(queue)==SUCCESS,40);
    check!(enqueue(&a)==SUCCESS&&enqueue(&b)==SUCCESS&&state(&mut qs)&&qs==(QueueState{count:2,index:0}),19);
    check!(enqueue(&discard)==BUFFER_INSUFFICIENT&&state(&mut qs)&&qs==(QueueState{count:2,index:0})&&witness.calls.load(Acquire)==0,20);
    if mode==b'O'{
        // Overflow did not consume or start playback; no packet/callback emitted.
        ((**player).destroy)(player);((**mix).destroy)(mix);((**eng_obj).destroy)(eng_obj);
        munmap(page,4096);
        return 32;
    }
    check!(((**play).set_play_state)(play,PLAYING)==SUCCESS,21);
    let result=(|| {
        for _ in 0..2000 {
            if witness.calls.load(Acquire)==1 {break;}
            if ((**play).get_play_state)(play,&mut st)==SUCCESS && st==STOPPED {
                check!(state(&mut qs)&&qs==(QueueState{count:2,index:0})&&witness.calls.load(Acquire)==0,37);
                return 22;
            }
            usleep(1000);
        }
        usleep(30000);
        check!(witness.calls.load(Acquire)==1&&state(&mut qs)&&qs==(QueueState{count:1,index:1}),23);
        check!(((**play).get_position)(play,&mut st)==SUCCESS&&st==10,24);
        check!(((**play).get_play_state)(play,&mut st)==SUCCESS&&st==PAUSED,25);
        check!(((**play).set_play_state)(play,PLAYING)==SUCCESS,27);
        {
            for _ in 0..5000 {
                if witness.calls.load(Acquire)==150 {break;}
                usleep(1000);
            }
            usleep(30000);
            check!(witness.calls.load(Acquire)==150&&state(&mut qs)&&qs==(QueueState{count:1,index:150}),42);
            check!(((**play).get_position)(play,&mut st)==SUCCESS&&st==0,43);
            check!(((**queue).clear)(queue)==SUCCESS&&state(&mut qs)&&qs==QueueState::default(),44);
            check!(enqueue(&packet(151))==SUCCESS&&((**play).set_play_state)(play,PLAYING)==SUCCESS,45);
        }
        let final_index=150;
        for _ in 0..5000 {
            if witness.calls.load(Acquire)==total {break;}
            usleep(1000);
        }
        check!(state(&mut qs)&&qs==(QueueState{count:0,index:final_index})&&((**play).get_position)(play,&mut st)==SUCCESS&&st==final_index*10,28);
        check!(witness.calls.load(Acquire)==total&&enqueue(&discard)==SUCCESS,29);
        0
    })();
    ((**player).destroy)(player);
    let finished=witness.exited.load(Acquire)&&witness.calls.load(Acquire)==total;
    check!(mprotect(page,4096,0)==0,46);
    usleep(30000);
    check!(munmap(page,4096)==0,47);
    ((**mix).destroy)(mix);((**eng_obj).destroy)(eng_obj);
    if result!=0 {return result;}
    check!(finished,30);
    // Recreate an engine to witness full release of the three fixture objects.
    let mut second=ptr::null();
    check!(slCreateEngine(&mut second,0,ptr::null(),0,ptr::null(),ptr::null())==SUCCESS&&!second.is_null(),35);
    ((**second).destroy)(second);
    if !test_receipts || emit(3,total,0){0}else{36}
}
#[cfg(not(authored_session))]
#[no_mangle]
pub extern "C" fn ddb_fixture_main(_:i32,_:*mut c_void,_:*mut c_void)->i32 {
    let mut mode=0u8;
    if unsafe{read(0,&mut mode,1)}!=1||![b'P',b'F',b'O'].contains(&mode){return 1;}
    unsafe{run(mode,true)}
}

/// Original authored activity/JNI regression sequence for integration into the
/// signed APK fixture. Emits only runtime AUDIO packets, never TEST records.
#[cfg(authored_session)]
#[no_mangle]
pub extern "C" fn ddb_run_authored_audio()->i32 { unsafe{run(b'P',false)} }
