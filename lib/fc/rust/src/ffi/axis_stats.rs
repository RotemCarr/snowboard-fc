//! C ABI for `fc/axis_stats.h`.

use core::ffi::c_int;

use crate::axis_stats::{AxisStats, StatsError, Summary};

// errno values differ between C libraries, so shim/fc_shim.c provides them.
extern "C" {
    static fc_rust_einval: c_int;
    static fc_rust_eoverflow: c_int;
}

#[no_mangle]
pub unsafe extern "C" fn fc_axis_stats_init(s: *mut AxisStats) {
    // `write`, not assignment: the C caller's struct may be uninitialised.
    unsafe { s.write(AxisStats::default()) }
}

#[no_mangle]
pub unsafe extern "C" fn fc_axis_stats_add(s: *mut AxisStats, sample: i32) {
    unsafe { &mut *s }.add(sample);
}

/// Returns 0, -EINVAL if there are no samples, or -EOVERFLOW if the result can't be trusted.
#[no_mangle]
pub unsafe extern "C" fn fc_axis_stats_result(s: *const AxisStats, out: *mut Summary) -> c_int {
    match unsafe { &*s }.summary() {
        Ok(summary) => {
            unsafe { out.write(summary) };
            0
        }
        Err(StatsError::NoSamples) => -unsafe { fc_rust_einval },
        Err(StatsError::Overflow) => -unsafe { fc_rust_eoverflow },
    }
}
