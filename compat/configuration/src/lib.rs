//! Bounded synthetic AConfiguration snapshot service. The pointer-shaped
//! handles are opaque tokens, never dereferenced by this implementation.

#![no_std]

use core::ptr;
use core::sync::atomic::{AtomicU64, Ordering};

/// Opaque C ABI handle, not an address of a memory-backed Android object.
#[repr(C)]
pub struct AConfiguration {
    _opaque: [u8; 0],
}

type Config = *mut AConfiguration;
const INVALID: i32 = -1;
const CAPACITY: usize = 16;
const INDEX_BITS: u32 = 5;
const INDEX_MASK: usize = (1 << INDEX_BITS) - 1;

// Atomically store all qualifiers, the live bit, and a generation together.
// State: [generation:29 | live:1 | sdk:16 | density:16 | orientation:2].
const ORIENTATION_SHIFT: u32 = 0;
const ORIENTATION_MASK: u64 = 3;
const DENSITY_SHIFT: u32 = 2;
const VERSION_SHIFT: u32 = 18;
const QUALIFIER_MASK: u64 = (1 << 34) - 1;
const SHORT_MASK: u64 = u16::MAX as u64;
const LIVE: u64 = 1 << 34;
const GENERATION_SHIFT: u32 = 35;
const GENERATION_LIMIT: u64 = (1 << 29) - 1;
const MAX_TOKEN_GENERATION: u64 = (usize::MAX >> INDEX_BITS) as u64;
const MAX_GENERATION: u64 = if GENERATION_LIMIT < MAX_TOKEN_GENERATION {
    GENERATION_LIMIT
} else {
    MAX_TOKEN_GENERATION
};

static SLOTS: [AtomicU64; CAPACITY] = [const { AtomicU64::new(0) }; CAPACITY];

struct Handle {
    slot: &'static AtomicU64,
    generation: u64,
}

fn decode(config: Config) -> Option<Handle> {
    let token = config.addr();
    let index = (token & INDEX_MASK).checked_sub(1)?;
    let generation = (token >> INDEX_BITS) as u64;
    if generation == 0 || generation > MAX_GENERATION {
        return None;
    }
    Some(Handle {
        slot: SLOTS.get(index)?,
        generation,
    })
}

impl Handle {
    fn is_current(&self, state: u64) -> bool {
        state & LIVE != 0 && (state >> GENERATION_SHIFT) == self.generation
    }

    fn read(&self) -> Option<u64> {
        let state = self.slot.load(Ordering::Relaxed);
        self.is_current(state).then_some(state & QUALIFIER_MASK)
    }

    fn modify(&self, f: impl Fn(u64) -> u64) {
        let mut state = self.slot.load(Ordering::Relaxed);
        while self.is_current(state) {
            match self.slot.compare_exchange_weak(
                state,
                f(state),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(observed) => state = observed,
            }
        }
    }
}

fn snapshot(config: Config) -> Option<u64> {
    decode(config)?.read()
}

#[no_mangle]
pub extern "C" fn AConfiguration_new() -> Config {
    for (index, slot) in SLOTS.iter().enumerate() {
        let mut state = slot.load(Ordering::Relaxed);
        while state & LIVE == 0 {
            let generation = state >> GENERATION_SHIFT;
            // Never wrap back to a prior generation, even after exhaustion.
            if generation == MAX_GENERATION {
                break;
            }
            let next = generation + 1;
            let replacement = (next << GENERATION_SHIFT) | LIVE;
            match slot.compare_exchange_weak(
                state,
                replacement,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    let token = ((next as usize) << INDEX_BITS) | (index + 1);
                    return ptr::without_provenance_mut(token);
                }
                Err(observed) => state = observed,
            }
        }
    }
    ptr::null_mut()
}

#[no_mangle]
pub extern "C" fn AConfiguration_delete(config: Config) {
    if let Some(handle) = decode(config) {
        handle.modify(|state| state & !(LIVE | QUALIFIER_MASK));
    }
}

#[no_mangle]
pub extern "C" fn AConfiguration_copy(dest: Config, source: Config) {
    // Preserve a valid destination when the source is unset/invalidated.
    if dest != source {
        if let (Some(values), Some(handle)) = (snapshot(source), decode(dest)) {
            handle.modify(|state| (state & !QUALIFIER_MASK) | values);
        }
    }
}

fn field(values: u64, shift: u32, mask: u64) -> i32 {
    ((values >> shift) & mask) as i32
}

fn get(config: Config, shift: u32, mask: u64) -> i32 {
    snapshot(config).map_or(INVALID, |values| field(values, shift, mask))
}

fn set(config: Config, shift: u32, mask: u64, value: i32) {
    if !(0..=mask as i32).contains(&value) {
        return;
    }
    if let Some(handle) = decode(config) {
        handle.modify(|state| (state & !(mask << shift)) | ((value as u64) << shift));
    }
}

macro_rules! qualifier {
    ($get:ident, $set:ident, $shift:ident, $mask:ident) => {
        #[no_mangle]
        pub extern "C" fn $get(config: Config) -> i32 {
            get(config, $shift, $mask)
        }

        #[no_mangle]
        pub extern "C" fn $set(config: Config, value: i32) {
            set(config, $shift, $mask, value);
        }
    };
}

qualifier!(AConfiguration_getOrientation, AConfiguration_setOrientation, ORIENTATION_SHIFT, ORIENTATION_MASK);
qualifier!(AConfiguration_getDensity, AConfiguration_setDensity, DENSITY_SHIFT, SHORT_MASK);
qualifier!(AConfiguration_getSdkVersion, AConfiguration_setSdkVersion, VERSION_SHIFT, SHORT_MASK);

#[no_mangle]
pub extern "C" fn AConfiguration_diff(a: Config, b: Config) -> i32 {
    let Some(first) = snapshot(a) else { return INVALID };
    if a == b {
        return 0;
    }
    let Some(second) = snapshot(b) else { return INVALID };
    let changed = first ^ second;
    // Android NDK ACONFIGURATION_ORIENTATION, DENSITY, VERSION bits only.
    let mut result = 0;
    if field(changed, ORIENTATION_SHIFT, ORIENTATION_MASK) != 0 {
        result |= 0x0080;
    }
    if field(changed, DENSITY_SHIFT, SHORT_MASK) != 0 {
        result |= 0x0100;
    }
    if field(changed, VERSION_SHIFT, SHORT_MASK) != 0 {
        result |= 0x0400;
    }
    result
}
