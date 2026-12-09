//! Exercise the production Win32 handler before the slower GPU build in CI.
#![cfg(test)]

extern crate self as aurora_gpui;

#[path = "../../crates/aurora-gpui/src/window_size.rs"]
pub mod window_size;

#[cfg(windows)]
#[path = "../../crates/aurora-gpui/src/window_constraints/windows.rs"]
mod windows;

#[cfg(windows)]
mod resource_tests;
