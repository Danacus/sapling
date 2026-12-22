// Everything is in the library, which Android loads as the app itself.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(desktop)]
fn main() {
    sapling_desktop::run();
}

// On Android the app is the library, but Gradle builds this target too, so it
// is empty there.
#[cfg(mobile)]
fn main() {}
