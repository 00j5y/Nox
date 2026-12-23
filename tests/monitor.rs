//! Runs the in-file tests of the macOS module on any host. System calls are
//! compiled, and read once for real, on macOS only.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

#[path = "../src/mac/monitor.rs"]
mod monitor;
