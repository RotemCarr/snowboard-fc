//! Flight logic, called from C. Each module here is pure safe Rust; its C interface
//! is the file of the same name in `ffi/`.
#![cfg_attr(not(test), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod arming;
pub mod axis_stats;

// Left out of `cargo test`: it needs the C shim, and std has its own panic handler.
#[cfg(not(test))]
mod ffi;
