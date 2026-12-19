/* One physical PAK handle, independent bounded cursors, including audio thread. */
#include <SDL.h>
#include <stdint.h>
#include <string.h>
#define BG_ASSET_PREFIX "@tsipak/"
extern int bg_pak_lookup(const void *data, const char *name, uint64_t *offset, uint64_t *size);
static SDL_RWops *pack;
static SDL_mutex *pack_lock;
static const void *pack_index;
typedef struct { Sint64 start, len, pos; } Slice;
static Slice *slice(SDL_RWops *rw) { return rw->hidden.unknown.data1; }
static Sint64 SDLCALL slice_size(SDL_RWops *rw) { return slice(rw)->len; }
static Sint64 SDLCALL slice_seek(SDL_RWops *rw, Sint64 offset, int whence) {
    Slice *s = slice(rw);
    Sint64 base;
    switch (whence) {
    case RW_SEEK_SET: base = 0; break;
    case RW_SEEK_CUR: base = s->pos; break;
    case RW_SEEK_END: base = s->len; break;
    default: return SDL_SetError("Invalid asset seek origin");
    }
    if (offset < -base || offset > s->len - base) return SDL_SetError("Asset seek out of bounds");
    return s->pos = base + offset;
}
static size_t SDLCALL slice_read(SDL_RWops *rw, void *ptr, size_t size, size_t count) {
    Slice *s = slice(rw);
    if (!size || !count || SDL_LockMutex(pack_lock) < 0) return 0;
    size_t available = (size_t)(s->len - s->pos) / size;
    if (count > available) count = available;
    size_t got = 0;
    if (count && SDL_RWseek(pack, s->start + s->pos, RW_SEEK_SET) >= 0) {
        size_t bytes = SDL_RWread(pack, ptr, 1, count * size);
        s->pos += bytes;
        got = bytes / size;
    }
    SDL_UnlockMutex(pack_lock);
    return got;
}
static size_t SDLCALL slice_write(SDL_RWops *rw, const void *ptr, size_t size, size_t n) {
    (void)rw; (void)ptr; (void)size; (void)n;
    SDL_SetError("PAK is read-only"); return 0;
}
static int SDLCALL slice_close(SDL_RWops *rw) {
    SDL_free(slice(rw)); SDL_FreeRW(rw); return 0;
}
void bg_pack_close(void) {
    if (pack) SDL_RWclose(pack);
    if (pack_lock) SDL_DestroyMutex(pack_lock);
    pack = NULL; pack_lock = NULL; pack_index = NULL;
}
int bg_pack_open(const char *path, const void *index, uint64_t size) {
    pack = SDL_RWFromFile(path, "rb");
    if (pack && SDL_RWsize(pack) == (Sint64)size) pack_lock = SDL_CreateMutex();
    if (!pack_lock) { bg_pack_close(); return SDL_SetError("Cannot open PAK for media"); }
    pack_index = index;
    return 0;
}
SDL_RWops *bg_asset_rw(const char *path) {
    if (strncmp(path, BG_ASSET_PREFIX, sizeof(BG_ASSET_PREFIX)-1)) return SDL_RWFromFile(path, "rb");
    uint64_t start, len;
    if (!pack_index || !bg_pak_lookup(pack_index, path + sizeof(BG_ASSET_PREFIX)-1, &start, &len)) {
        SDL_SetError("Missing PAK asset: %s", path); return NULL;
    }
    SDL_RWops *rw = SDL_AllocRW();
    if (!rw) return NULL;
    Slice *s = SDL_malloc(sizeof(*s));
    if (!s) { SDL_FreeRW(rw); SDL_OutOfMemory(); return NULL; }
    *s = (Slice){(Sint64)start,(Sint64)len,0};
    rw->size = slice_size; rw->seek = slice_seek; rw->read = slice_read;
    rw->write = slice_write; rw->close = slice_close;
    rw->type = SDL_RWOPS_UNKNOWN; rw->hidden.unknown.data1 = s;
    return rw;
}
