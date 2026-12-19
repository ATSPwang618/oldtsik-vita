use std::{env, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=platform/media.c");
    println!("cargo:rerun-if-changed=platform/pack_rw.c");
    println!("cargo:rerun-if-changed=platform/lifecycle.c");
    println!("cargo:rerun-if-changed=platform/title_video.c");
    println!("cargo:rerun-if-changed=platform/title_gxm.inc");
    println!("cargo:rerun-if-changed=../tools/prepare-vita-gxm.py");
    println!("cargo:rerun-if-env-changed=BG_GXM_SOURCE");
    if env::var_os("CARGO_FEATURE_MEDIA").is_none() {
        return;
    }
    let target = env::var("TARGET").unwrap();
    let vita = target.contains("vita");
    let windows = target.contains("windows");
    println!("cargo:rerun-if-env-changed=BG_SDL_PREFIX");
    let mut cc = cc::Build::new();
    cc.file("platform/media.c")
        .file("platform/pack_rw.c")
        .file("platform/title_video.c")
        .file("platform/lifecycle.c");
    if env::var_os("CARGO_FEATURE_TEST_INPUT").is_some() {
        cc.define("BG_TEST_INPUT", None);
    }
    if vita {
        let sdk = env::var("VITASDK").expect("VITASDK required");
        let source = env::var("BG_GXM_SOURCE")
            .expect("Run tools/build-vita.sh to prepare pinned SDL GXM source");
        cc.define("__VITA__", None);
        cc.file(format!(
            "{source}/src/render/vitagxm/SDL_render_vita_gxm_bg.c"
        ))
        .include("platform")
        .include(format!("{sdk}/arm-vita-eabi/include/SDL2"))
        .include(format!("{source}/include"))
        .flag("-std=gnu11");
        cc.compiler(format!("{sdk}/bin/arm-vita-eabi-gcc"))
            .archiver(format!("{sdk}/bin/arm-vita-eabi-ar"))
            .include(format!("{sdk}/arm-vita-eabi/include/SDL2"));
    } else if windows {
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
    if vita {
        println!("cargo:rustc-link-lib=SceAvPlayer_stub");
    }
    if vita {
        let sdk = env::var("VITASDK").unwrap();
        let out = Command::new("pkg-config")
            .env(
                "PKG_CONFIG_PATH",
                format!("{sdk}/arm-vita-eabi/lib/pkgconfig"),
            )
            .args([
                "--libs",
                "--static",
                "sdl2",
                "SDL2_image",
                "SDL2_ttf",
                "SDL2_mixer",
            ])
            .output()
            .expect("Vita pkg-config");
        assert!(out.status.success(), "Vita dependencies");
        for flag in String::from_utf8(out.stdout).unwrap().split_whitespace() {
            if let Some(lib) = flag.strip_prefix("-l") {
                println!("cargo:rustc-link-lib={lib}");
            } else if let Some(path) = flag.strip_prefix("-L") {
                println!("cargo:rustc-link-search=native={path}");
            }
        }
    } else {
        for lib in ["SDL2_image", "SDL2_ttf", "SDL2_mixer", "SDL2"] {
            println!("cargo:rustc-link-lib={lib}");
        }
    }
}
