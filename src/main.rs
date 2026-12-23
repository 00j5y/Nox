#[cfg(target_os = "macos")]
mod mac;

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    eprintln!("Nox requires macOS 14 or newer. Use cargo test for portable checks.");
    std::process::ExitCode::FAILURE
}
