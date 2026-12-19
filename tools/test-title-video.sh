#!/bin/sh
set -eu
cd "$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)"
mkdir -p native/validation
binary=$(mktemp /tmp/blueglass-video-test.XXXXXX)
trap 'rm -f -- "$binary"' EXIT HUP INT TERM
cc -std=gnu11 -g -O1 -Wall -Wextra -Werror -Wno-misleading-indentation \
    -fsanitize=address,undefined -Itests/title_video_mock \
    $(pkg-config --cflags sdl2) tests/title_video_mock/lifecycle.c \
    $(pkg-config --libs sdl2) -o "$binary"
if SDL_VIDEODRIVER=dummy "$binary" > native/validation/title-video-lifecycle.txt 2>&1; then
    cat native/validation/title-video-lifecycle.txt
else
    cat native/validation/title-video-lifecycle.txt >&2
    exit 1
fi

cc -std=gnu11 -g -O1 -Wall -Wextra -Werror -fsanitize=address,undefined \
    tests/title_video_mock/gxm.c -o "$binary"
if "$binary" > native/validation/title-video-gxm-wrapper.txt 2>&1; then
    cat native/validation/title-video-gxm-wrapper.txt
else
    cat native/validation/title-video-gxm-wrapper.txt >&2
    exit 1
fi

cc -std=gnu11 -g -O1 -Wall -Wextra -Werror -fsanitize=address,undefined \
    -Itests/title_video_mock tests/title_video_mock/native_lifecycle.c -o "$binary"
if "$binary" > native/validation/title-video-native-lifecycle.txt 2>&1; then
    cat native/validation/title-video-native-lifecycle.txt
else
    cat native/validation/title-video-native-lifecycle.txt >&2
    exit 1
fi
