#![no_std]
use core::sync::atomic::{AtomicBool, Ordering};

static INITIALIZED: AtomicBool = AtomicBool::new(false);

extern "C" fn initialize() {
    INITIALIZED.store(true, Ordering::Release);
}

#[used]
#[link_section = ".init_array"]
static INITIALIZER: extern "C" fn() = initialize;

/// Real separate app-owned DT_NEEDED library. Its constructor and supplied
/// AConfiguration values must participate in the final color.
#[no_mangle]
pub extern "C" fn external_color_transform(value: i32, density: i32, orientation: i32) -> i32 {
    if !INITIALIZED.load(Ordering::Acquire) || !(1..=355).contains(&density)
        || !(1..=2).contains(&orientation)
    {
        return -1;
    }
    (value ^ ((density & 255) << 16) ^ (orientation << 8) ^ 3) & 0x00ff_ffff
}
