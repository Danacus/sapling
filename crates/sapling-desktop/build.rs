//! Tauri's build step. On Android `sherpa-onnx-sys` links shared and packages
//! its libraries by finding a Tauri project beside Cargo's target directory, so
//! that build uses its own `target/` (`package.json`).

fn main() {
    tauri_build::build();
}
