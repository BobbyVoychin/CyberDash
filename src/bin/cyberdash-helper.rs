#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    cyberdash::win::helper::run();
}
