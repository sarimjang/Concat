// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Where the test binaries find ONNX Runtime at load time.

fn main() {
    // The hermetic tests in jev.rs and search.rs re-exec this binary with
    // env_clear, and a process with no environment has no
    // DYLD_FALLBACK_LIBRARY_PATH to fall back on: dyld then has only the
    // binary's own rpath to find libonnxruntime.1.dylib by.
    //
    // ort-sys copies the dylib beside the artifacts it builds: the profile
    // directory, deps/ and examples/. A plain Cargo build puts a test
    // binary in deps/, next to the dylib; Cargo keeps each unit's output
    // in its own directory under build/, three levels below the profile
    // directory, so that place is named too. Every path is relative to the
    // executable, never to this machine.
    //
    // `rustc-link-arg` rather than `rustc-link-arg-tests`: the latter is for
    // `[[test]]` targets, and the hermetic tests are unit tests in the lib.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        for path in [
            "@loader_path",
            "@loader_path/deps",
            "@loader_path/../../..",
            "@loader_path/../../../deps",
        ] {
            println!("cargo:rustc-link-arg=-Wl,-rpath,{path}");
        }
    }
}
