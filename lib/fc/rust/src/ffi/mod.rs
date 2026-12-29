//! The C ABI. All `unsafe` in the crate lives here. build.rs generates one C header
//! per module.
//!
//! Callers must pass valid, non-null, aligned pointers.

mod arming;
mod axis_stats;

use core::panic::PanicInfo;

// Implemented in shim/fc_shim.c.
extern "C" {
    fn fc_rust_panic(file: *const u8, file_len: usize, line: u32) -> !;
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let (file, line) = info.location().map_or(("?", 0), |l| (l.file(), l.line()));
    unsafe { fc_rust_panic(file.as_ptr(), file.len(), line) }
}
