use std::env;
use std::path::Path;

fn main() {
    build_mmkv_bridge();
    let windows = tauri_build::WindowsAttributes::new()
        .app_manifest(include_str!("windows/app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to run tauri-build");
}

fn build_mmkv_bridge() {
    let bridge_root = Path::new("mmkv-bridge");
    let core_dir = bridge_root.join("Core");

    if !core_dir.exists() {
        return;
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-nullability-completeness")
        .flag_if_supported("-Wno-unused-function")
        .flag_if_supported("-Wno-unused-variable");

    if target_env == "msvc" {
        build.flag_if_supported("/std:c++20");
    } else {
        build.flag_if_supported("-std=c++20");
    }

    if matches!(target_os.as_str(), "macos" | "ios") {
        build
            .flag_if_supported("-xobjective-c++")
            .flag_if_supported("-mmacosx-version-min=11.0");
    }

    build.define("MMKV_EMBED_ZLIB", Some("1"));

    build.include(&core_dir);
    build.include(core_dir.join("aes"));
    build.include(core_dir.join("aes/openssl"));
    build.include(core_dir.join("crc32"));
    build.include(core_dir.join("crc32/zlib"));
    build.include(bridge_root);

    let mut sources = vec![
        "MMBuffer.cpp",
        "MMKV.cpp",
        "MMKV_IO.cpp",
        "MMKVLog.cpp",
        "CodedInputData.cpp",
        "CodedInputDataCrypt.cpp",
        "CodedOutputData.cpp",
        "KeyValueHolder.cpp",
        "MiniPBCoder.cpp",
        "PBUtility.cpp",
        "InterProcessLock.cpp",
        "MemoryFile.cpp",
        "ThreadLock.cpp",
        "aes/AESCrypt.cpp",
        "aes/openssl/openssl_aes_core.cpp",
        "aes/openssl/openssl_cfb128.cpp",
        "aes/openssl/openssl_md5_dgst.cpp",
        "aes/openssl/openssl_md5_one.cpp",
        "crc32/zlib/crc32.cpp",
    ];

    match target_os.as_str() {
        "windows" => {
            build.define("UNICODE", None);
            build.define("_UNICODE", None);
            sources.extend([
                "InterProcessLock_Win32.cpp",
                "MemoryFile_Win32.cpp",
                "ThreadLock_Win32.cpp",
            ]);
        }
        "macos" | "ios" => {
            sources.extend([
                "MMKV_OSX.cpp",
                "CodedInputData_OSX.cpp",
                "CodedInputDataCrypt_OSX.cpp",
                "MiniPBCoder_OSX.cpp",
                "MemoryFile_OSX.cpp",
            ]);
        }
        _ => {
            sources.extend([
                "MMKV_Android.cpp",
                "MMKVLog_Android.cpp",
                "MemoryFile_Android.cpp",
                "MemoryFile_Linux.cpp",
                "InterProcessLock_Android.cpp",
            ]);
        }
    }

    for file in &sources {
        let path = core_dir.join(file);
        build.file(&path);
        println!("cargo:rerun-if-changed={}", path.display());
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch == "aarch64" {
        build.file(core_dir.join("crc32/crc32_armv8.cpp"));
        println!(
            "cargo:rerun-if-changed={}",
            core_dir.join("crc32/crc32_armv8.cpp").display()
        );

        let asm_file = core_dir.join("aes/openssl/openssl_aesv8-armx.S");
        let mut asm_build = cc::Build::new();
        asm_build
            .file(&asm_file)
            .include(core_dir.join("aes/openssl"))
            .flag_if_supported("-mmacosx-version-min=11.0")
            .compile("mmkv_bridge_arm64");
        println!("cargo:rerun-if-changed={}", asm_file.display());
    }

    build.file(bridge_root.join("bridge.cpp"));
    println!("cargo:rerun-if-changed={}", bridge_root.join("bridge.cpp").display());
    println!("cargo:rerun-if-changed={}", bridge_root.join("bridge.h").display());

    build.compile("mmkv_bridge");

    if matches!(target_os.as_str(), "macos" | "ios") {
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
}
