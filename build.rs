//! Builds the voice library, kokoro.cpp, when the `local-tts` feature is on.
//!
//! It is a separate shared object on purpose: it carries its own ggml, which
//! must not meet the copy inside the transcription library.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "local-tts")]
    voice::build();
}

#[cfg(feature = "local-tts")]
mod voice {
    use std::{env, fs, path::PathBuf};

    pub fn build() {
        let source = PathBuf::from("vendor/kokoro.cpp");
        if !source.join("ggml/CMakeLists.txt").exists() {
            panic!("vendor/kokoro.cpp is missing: run `git submodule update --init --recursive`");
        }
        println!("cargo:rerun-if-changed=vendor/kokoro.cpp/src");
        println!("cargo:rerun-if-changed=vendor/kokoro.cpp/CMakeLists.txt");
        let out = cmake::Config::new(&source)
            .profile("Release")
            .define("KOKORO_STATIC", "OFF")
            .define("KOKORO_VULKAN", "ON")
            .define("KOKORO_BUILD_CLI", "OFF")
            .define("KOKORO_BUILD_TESTS", "OFF")
            .build_target("kokoro")
            .build();
        let library = out.join("build/libkokoro.so");
        assert!(library.exists(), "kokoro.cpp did not produce libkokoro.so");

        // Beside the executable, where installers and the program look for it.
        let target = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        // Cargo has changed how deep this is, but not the folder called build.
        let build = target.ancestors().find(|p| p.ends_with("build"));
        let profile = build.and_then(|p| p.parent()).expect("no build folder");
        fs::copy(&library, profile.join("libkokoro.so")).expect("cannot copy libkokoro.so");
        println!("cargo:rustc-env=KDEDIVE_KOKORO_BUILT={}", library.display());
    }
}
