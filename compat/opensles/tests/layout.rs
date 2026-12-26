use ddb_opensles::abi::*;
use std::mem::{size_of,offset_of};
#[test]
fn pinned_ndk_layout_is_pointer_to_pointer_and_correct_slots() {
    let p=size_of::<usize>();
    assert_eq!(p,8);
    assert_eq!(size_of::<InterfaceId>(),16);
    assert_eq!(size_of::<Object>(),p);
    assert_eq!(size_of::<ObjectVtable>(),10*p);
    assert_eq!(offset_of!(ObjectVtable,get_state),2*p);
    assert_eq!(offset_of!(ObjectVtable,get_interface),3*p);
    assert_eq!(offset_of!(ObjectVtable,destroy),6*p);
    assert_eq!(size_of::<EngineVtable>(),15*p);
    assert_eq!(offset_of!(EngineVtable,create_audio_player),2*p);
    assert_eq!(offset_of!(EngineVtable,create_output_mix),7*p);
    assert_eq!(size_of::<PlayVtable>(),12*p);
    assert_eq!(offset_of!(PlayVtable,get_position),3*p);
    assert_eq!(size_of::<QueueVtable>(),4*p);
    assert_eq!(offset_of!(QueueVtable,register_callback),3*p);
    assert_eq!(size_of::<PcmFormat>(),28);
    assert_eq!(size_of::<QueueLocator>(),8);
    assert_eq!(size_of::<QueueState>(),8);
    assert_eq!(size_of::<OutputLocator>(),16);
    assert_eq!(offset_of!(OutputLocator,output_mix),8);
    assert_eq!(size_of::<DataSource>(),16);
    assert_eq!(size_of::<DataSink>(),16);
}
