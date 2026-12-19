#!/bin/sh
# The pinned full container already carries target packages. Do not mutate it.
set -eu
: "${VITASDK:?Set VITASDK to the SDK root installed by the build environment}"
for tool in arm-vita-eabi-gcc vita-elf-create vita-make-fself vita-mksfoex vita-pack-vpk; do
    if [ ! -x "$VITASDK/bin/$tool" ]; then
        printf 'Invalid VITASDK=%s: missing executable bin/%s\n' "$VITASDK" "$tool" >&2
        exit 1
    fi
done
export PKG_CONFIG_LIBDIR="$VITASDK/arm-vita-eabi/lib/pkgconfig"
# A host SDL installation must not satisfy a Vita dependency check.
unset PKG_CONFIG_PATH
if ! pkg-config --exists sdl2 SDL2_image SDL2_ttf SDL2_mixer; then
    printf 'Missing Vita SDL dependencies under VITASDK=%s; check the pinned full SDK image.\n' "$VITASDK" >&2
    exit 1
fi
version=$(pkg-config --modversion sdl2)
if [ "$version" != 2.32.8 ]; then
    printf 'GXM ABI requires SDL 2.32.8, SDK reports %s; review before updating the image.\n' "$version" >&2
    exit 1
fi
# --static traverses private codec/font dependencies used by the final VPK link.
pkg-config --libs --static sdl2 SDL2_image SDL2_ttf SDL2_mixer
printf 'Vita SDK preflight passed: VITASDK=%s SDL=%s\n' "$VITASDK" "$version"
