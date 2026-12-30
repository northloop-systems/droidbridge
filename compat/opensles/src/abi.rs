//! The part of the C interface of OpenSL ES 1.0.1 that is implemented, as in the headers
//! of NDK r26. A function that is missing here is null.
use core::ffi::{c_char, c_void};

pub type ResultCode = u32;
pub const SUCCESS: ResultCode = 0;
pub const PRECONDITIONS: ResultCode = 1;
pub const INVALID: ResultCode = 2;
pub const IO_ERROR: ResultCode = 6;
pub const BUFFER_INSUFFICIENT: ResultCode = 7;
pub const UNSUPPORTED: ResultCode = 12;
pub const UNREALIZED: u32 = 1;
pub const REALIZED: u32 = 2;
pub const STOPPED: u32 = 1;
pub const PAUSED: u32 = 2;
pub const PLAYING: u32 = 3;
pub const PCM: u32 = 2;
pub const OUTPUT_MIX: u32 = 4;
pub const BUFFER_QUEUE: u32 = 6;
pub const ANDROID_SIMPLE_QUEUE: u32 = 0x800007bd;
pub const LITTLE_ENDIAN: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct InterfaceId {
    pub time_low: u32,
    pub time_mid: u16,
    pub time_hi_and_version: u16,
    pub clock_seq: u16,
    pub node: [u8; 6],
}
pub type Iid = *const InterfaceId;
const NODE: [u8; 6] = [0, 2, 0xa5, 0xd5, 0xc5, 0x1b];
pub const ENGINE_ID: InterfaceId = InterfaceId { time_low: 0x8d97c260, time_mid: 0xddd4, time_hi_and_version: 0x11db, clock_seq: 0x958f, node: NODE };
pub const PLAY_ID: InterfaceId = InterfaceId { time_low: 0xef0bd9c0, time_mid: 0xddd7, time_hi_and_version: 0x11db, clock_seq: 0xbf49, node: NODE };
pub const QUEUE_ID: InterfaceId = InterfaceId { time_low: 0x198e4940, time_mid: 0xc5d7, time_hi_and_version: 0x11df, clock_seq: 0xa2a6, node: NODE };
/// The queue of the standard, which works in the same way.
pub const STANDARD_QUEUE_ID: InterfaceId = InterfaceId { time_low: 0x2bc99cc0, time_mid: 0xddd4, time_hi_and_version: 0x11db, clock_seq: 0x8d99, node: NODE };
pub const VOLUME_ID: InterfaceId = InterfaceId { time_low: 0x09e8ede0, time_mid: 0xddde, time_hi_and_version: 0x11db, clock_seq: 0xb4f6, node: NODE };
pub const CONFIGURATION_ID: InterfaceId = InterfaceId { time_low: 0x89f6a7e0, time_mid: 0xbeac, time_hi_and_version: 0x11df, clock_seq: 0x8b5c, node: NODE };
pub const RECORD_ID: InterfaceId = InterfaceId { time_low: 0xc5657aa0, time_mid: 0xdddb, time_hi_and_version: 0x11db, clock_seq: 0x82f7, node: NODE };

pub type Object = *const *const ObjectVtable;
pub type Engine = *const *const EngineVtable;
pub type Play = *const *const PlayVtable;
pub type Queue = *const *const QueueVtable;
pub type Volume = *const *const VolumeVtable;
pub type Configuration = *const *const ConfigurationVtable;
pub type BufferCallback = unsafe extern "C" fn(Queue, *mut c_void);
pub type Unimplemented = Option<unsafe extern "C" fn()>;

#[repr(C)]
pub struct EngineOption { pub feature: u32, pub data: u32 }
#[repr(C)]
pub struct QueueLocator { pub locator_type: u32, pub num_buffers: u32 }
#[repr(C)]
pub struct OutputLocator { pub locator_type: u32, pub output_mix: Object }
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PcmFormat {
    pub format_type: u32, pub num_channels: u32, pub samples_per_sec: u32,
    pub bits_per_sample: u32, pub container_size: u32, pub channel_mask: u32,
    pub endianness: u32,
}
#[repr(C)]
pub struct DataSource { pub locator: *mut c_void, pub format: *mut c_void }
#[repr(C)]
pub struct DataSink { pub locator: *mut c_void, pub format: *mut c_void }
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct QueueState { pub count: u32, pub index: u32 }

#[repr(C)]
pub struct ObjectVtable {
    pub realize: unsafe extern "C" fn(Object, u32) -> ResultCode,
    pub resume: Unimplemented,
    pub get_state: unsafe extern "C" fn(Object, *mut u32) -> ResultCode,
    pub get_interface: unsafe extern "C" fn(Object, Iid, *mut c_void) -> ResultCode,
    pub register_callback: Unimplemented,
    pub abort_async: Unimplemented,
    pub destroy: unsafe extern "C" fn(Object),
    pub set_priority: Unimplemented,
    pub get_priority: Unimplemented,
    pub set_loss_of_control: Unimplemented,
}
#[repr(C)]
pub struct EngineVtable {
    pub create_led: Unimplemented,
    pub create_vibra: Unimplemented,
    pub create_audio_player: unsafe extern "C" fn(Engine, *mut Object, *mut DataSource, *mut DataSink, u32, *const Iid, *const u32) -> ResultCode,
    pub create_recorder: Unimplemented,
    pub create_midi: Unimplemented,
    pub create_listener: Unimplemented,
    pub create_3dgroup: Unimplemented,
    pub create_output_mix: unsafe extern "C" fn(Engine, *mut Object, u32, *const Iid, *const u32) -> ResultCode,
    pub create_metadata: Unimplemented,
    pub create_extension: Unimplemented,
    pub query_num_interfaces: Unimplemented,
    pub query_interfaces: Unimplemented,
    pub query_num_extensions: Unimplemented,
    pub query_extension: Unimplemented,
    pub is_extension_supported: Unimplemented,
}
#[repr(C)]
pub struct PlayVtable {
    pub set_play_state: unsafe extern "C" fn(Play, u32) -> ResultCode,
    pub get_play_state: unsafe extern "C" fn(Play, *mut u32) -> ResultCode,
    pub get_duration: unsafe extern "C" fn(Play, *mut u32) -> ResultCode,
    pub get_position: unsafe extern "C" fn(Play, *mut u32) -> ResultCode,
    pub register_callback: Unimplemented,
    pub set_mask: Unimplemented,
    pub get_mask: Unimplemented,
    pub set_marker: Unimplemented,
    pub clear_marker: Unimplemented,
    pub get_marker: Unimplemented,
    pub set_period: Unimplemented,
    pub get_period: Unimplemented,
}
#[repr(C)]
pub struct QueueVtable {
    pub enqueue: unsafe extern "C" fn(Queue, *const c_void, u32) -> ResultCode,
    pub clear: unsafe extern "C" fn(Queue) -> ResultCode,
    pub get_state: unsafe extern "C" fn(Queue, *mut QueueState) -> ResultCode,
    pub register_callback: unsafe extern "C" fn(Queue, Option<BufferCallback>, *mut c_void) -> ResultCode,
}
/// Levels are in hundredths of a decibel, and zero is the loudest.
#[repr(C)]
pub struct VolumeVtable {
    pub set_level: unsafe extern "C" fn(Volume, i16) -> ResultCode,
    pub get_level: unsafe extern "C" fn(Volume, *mut i16) -> ResultCode,
    pub get_most: unsafe extern "C" fn(Volume, *mut i16) -> ResultCode,
    pub set_mute: unsafe extern "C" fn(Volume, u32) -> ResultCode,
    pub get_mute: unsafe extern "C" fn(Volume, *mut u32) -> ResultCode,
    pub enable_stereo: Unimplemented,
    pub is_enabled_stereo: Unimplemented,
    pub set_stereo: Unimplemented,
    pub get_stereo: Unimplemented,
}
#[repr(C)]
pub struct ConfigurationVtable {
    pub set: unsafe extern "C" fn(Configuration, *const c_char, *const c_void, u32) -> ResultCode,
    pub get: unsafe extern "C" fn(Configuration, *const c_char, *mut u32, *mut c_void) -> ResultCode,
    pub acquire_java: unsafe extern "C" fn(Configuration, u32, *mut *mut c_void) -> ResultCode,
    pub release_java: unsafe extern "C" fn(Configuration, u32) -> ResultCode,
}
