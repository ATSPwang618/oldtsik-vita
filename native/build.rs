use std::{env, process::Command};
fn main() {
    assert!(
        env::var("CARGO_CFG_TARGET_OS").unwrap() != "vita"
            || env::var_os("CARGO_FEATURE_MEDIA").is_none(),
        "SDL media is desktop-only; use native-video on Vita"
    );
    println!("cargo:rerun-if-changed=platform/media.c");
    println!("cargo:rerun-if-changed=platform/desktop.c");
    assert!(
        !(env::var_os("CARGO_FEATURE_NATIVE_FRONTEND").is_some()
            && env::var_os("CARGO_FEATURE_MEDIA").is_some()),
        "native-frontend and SDL media are separate backends"
    );
    println!("cargo:rerun-if-changed=platform/render_work.h");
    println!("cargo:rerun-if-changed=platform/console_log.c");
    println!("cargo:rerun-if-changed=platform/pack_rw.c");
    if env::var_os("CARGO_FEATURE_NATIVE_ASSETS").is_some() {
        build_native_assets();
    }
    if env::var_os("CARGO_FEATURE_NATIVE_FRONTEND").is_some() {
        for file in ["runtime.c", "runtime.h"] {
            println!("cargo:rerun-if-changed=platform/system/{file}");
        }
        if env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita" {
            let sdk = env::var("VITASDK").expect("VITASDK required for native platform");
            cc::Build::new()
                .file("platform/system/runtime.c")
                .compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
                .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
                .include(format!("{sdk}/arm-vita-eabi/include"))
                .flag("-std=c11")
                .flag("-Wall")
                .flag("-Wextra")
                .flag("-Werror")
                .flag("-Wno-misleading-indentation")
                .compile("bg_native_system");
            println!("cargo:rustc-link-search=native={sdk}/arm-vita-eabi/lib");
            for lib in [
                "SceCtrl_stub",
                "SceTouch_stub",
                "ScePower_stub",
                "SceAppMgr_stub",
                "SceProcessmgr_stub",
                "SceLibKernel_stub",
            ] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
    }
    if env::var_os("CARGO_FEATURE_NATIVE_AUDIO").is_some() {
        println!("cargo:rerun-if-changed=platform/system/audio.c");
        if env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita" {
            let sdk = env::var("VITASDK").expect("VITASDK required for audio output");
            cc::Build::new()
                .file("platform/system/audio.c")
                .compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
                .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
                .include(format!("{sdk}/arm-vita-eabi/include"))
                .flag("-std=c11")
                .flag("-Wall")
                .flag("-Wextra")
                .flag("-Werror")
                .compile("bg_native_audio");
            println!("cargo:rustc-link-search=native={sdk}/arm-vita-eabi/lib");
            println!("cargo:rustc-link-lib=SceAudio_stub");
        }
    }
    if env::var_os("CARGO_FEATURE_NATIVE_VIDEO").is_some() {
        for file in ["video.c", "video.h"] {
            println!("cargo:rerun-if-changed=platform/system/{file}");
        }
        if env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita" {
            let sdk = env::var("VITASDK").expect("VITASDK required for native video");
            cc::Build::new()
                .file("platform/system/video.c")
                .compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
                .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
                .include(format!("{sdk}/arm-vita-eabi/include"))
                .flag("-std=c11")
                .flag("-Wall")
                .flag("-Wextra")
                .flag("-Werror")
                .flag("-Wno-misleading-indentation")
                .compile("bg_native_video");
            for lib in [
                "SceAvPlayer_stub",
                "SceSysmodule_stub",
                "SceIofilemgr_stub",
                "SceLibKernel_stub",
                "pthread",
            ] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
    }
    let native_gxm = env::var_os("CARGO_FEATURE_NATIVE_GXM").is_some();
    let media = env::var_os("CARGO_FEATURE_MEDIA").is_some();
    if native_gxm {
        assert!(
            !media,
            "native-gxm and SDL media are separate backends; do not combine features"
        );
        for file in [
            "device.c",
            "device.h",
            "contract.h",
            "console.c",
            "texture_v.h",
            "texture_f.h",
            "shader-provenance.json",
        ] {
            println!("cargo:rerun-if-changed=platform/gxm/{file}");
        }
        if env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita" {
            let sdk = env::var("VITASDK").expect("VITASDK required for native GXM");
            cc::Build::new()
                .file("platform/gxm/device.c")
                .file("platform/gxm/console.c")
                .compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
                .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
                .include(format!("{sdk}/arm-vita-eabi/include"))
                .flag("-std=c11")
                .flag("-Wall")
                .flag("-Wextra")
                .flag("-Werror")
                .flag("-Wno-misleading-indentation")
                .compile("bg_native_gxm");
            println!("cargo:rustc-link-search=native={sdk}/arm-vita-eabi/lib");
            for lib in [
                "SceGxm_stub",
                "SceDisplay_stub",
                "SceCtrl_stub",
                "SceLibKernel_stub",
                "m",
            ] {
                println!("cargo:rustc-link-lib={lib}");
            }
        }
        return;
    }
    if !media {
        return;
    }
    let target = env::var("TARGET").unwrap();
    let windows = target.contains("windows");
    println!("cargo:rerun-if-env-changed=BG_SDL_PREFIX");
    let mut cc = cc::Build::new();
    cc.file("platform/media.c")
        .file("platform/pack_rw.c")
        .file("platform/console_log.c")
        .file("platform/desktop.c");
    if env::var_os("CARGO_FEATURE_TEST_INPUT").is_some() {
        cc.define("BG_TEST_INPUT", None);
    }
    if windows {
        let prefix = env::var("BG_SDL_PREFIX").expect("BG_SDL_PREFIX for MinGW SDL dependencies");
        cc.compiler("x86_64-w64-mingw32-gcc")
            .archiver("x86_64-w64-mingw32-ar")
            .include(format!("{prefix}/include/SDL2"));
        println!("cargo:rustc-link-search=native={prefix}/lib");
    } else {
        let out = Command::new("pkg-config")
            .args(["--cflags", "sdl2", "SDL2_image", "SDL2_ttf", "SDL2_mixer"])
            .output()
            .expect("pkg-config");
        assert!(out.status.success(), "SDL dev libraries required");
        for flag in String::from_utf8(out.stdout).unwrap().split_whitespace() {
            cc.flag(flag);
        }
    }
    cc.compile("bgmedia");
    for lib in ["SDL2_image", "SDL2_ttf", "SDL2_mixer", "SDL2"] {
        println!("cargo:rustc-link-lib={lib}");
    }
}

fn build_native_assets() {
    for file in ["codec.h", "png.c", "font.c"] {
        println!("cargo:rerun-if-changed=platform/assets/{file}");
    }
    let vita = env::var("CARGO_CFG_TARGET_OS").unwrap() == "vita";
    let mut cc = cc::Build::new();
    cc.file("platform/assets/png.c")
        .file("platform/assets/font.c");
    let mut command = Command::new("pkg-config");
    if vita {
        let sdk = env::var("VITASDK").expect("VITASDK required");
        cc.compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
            .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
            .include(format!("{sdk}/arm-vita-eabi/include"))
            .include(format!("{sdk}/arm-vita-eabi/include/freetype2"));
        command
            .env(
                "PKG_CONFIG_LIBDIR",
                format!("{sdk}/arm-vita-eabi/lib/pkgconfig"),
            )
            .env_remove("PKG_CONFIG_PATH");
    }
    let out = command
        .args(["--cflags", "--libs", "--static", "freetype2", "libpng"])
        .output()
        .expect("native codec pkg-config");
    assert!(
        out.status.success(),
        "FreeType/libpng development libraries required"
    );
    let flags = String::from_utf8(out.stdout).unwrap();
    for f in flags.split_whitespace() {
        if f.starts_with("-I") && !vita {
            cc.flag(f);
        }
    }
    cc.flag("-std=c11")
        .flag("-Wall")
        .flag("-Wextra")
        .flag("-Werror")
        .flag("-Wno-misleading-indentation")
        .compile("bg_native_assets");
    for flag in flags.split_whitespace() {
        if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib={lib}");
        } else if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        }
    }
}
