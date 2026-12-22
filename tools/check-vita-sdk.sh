#!/bin/sh
# Installed SDK only. Native Vita has no SDL/vitaGL/vita2d build dependency.
set -eu
: "${VITASDK:?Set VITASDK to the SDK root installed by the build environment}"
for tool in arm-vita-eabi-gcc arm-vita-eabi-nm vita-elf-create vita-make-fself vita-mksfoex vita-pack-vpk; do
    if [ ! -x "$VITASDK/bin/$tool" ]; then
        printf 'Invalid VITASDK=%s: missing executable bin/%s\n' "$VITASDK" "$tool" >&2
        exit 1
    fi
done
for lib in SceGxm SceDisplay SceCtrl SceTouch ScePower SceAppMgr SceProcessmgr SceLibKernel SceAudio SceAvPlayer SceSysmodule SceIofilemgr; do
    if [ ! -f "$VITASDK/arm-vita-eabi/lib/lib${lib}_stub.a" ]; then
        printf 'Missing native Vita import %s under VITASDK=%s\n' "$lib" "$VITASDK" >&2
        exit 1
    fi
done
if [ ! -f "$VITASDK/arm-vita-eabi/lib/libpthread.a" ]; then
    printf 'Missing native Vita pthread under VITASDK=%s\n' "$VITASDK" >&2
    exit 1
fi
export PKG_CONFIG_LIBDIR="$VITASDK/arm-vita-eabi/lib/pkgconfig"
unset PKG_CONFIG_PATH
if ! pkg-config --exists freetype2 libpng; then
    printf 'Missing Vita FreeType/libpng dependencies under VITASDK=%s\n' "$VITASDK" >&2
    exit 1
fi
pkg-config --libs --static freetype2 libpng
printf 'Vita SDK preflight passed: native GXM/AvPlayer/Audio/FreeType/libpng VITASDK=%s\n' "$VITASDK"
pkg-config --modversion freetype2 libpng
