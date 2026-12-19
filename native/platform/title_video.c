/* Optional, silent Vita title movies. All player control is on the UI thread.
 * The decoder's callback allocations stay alive until Close succeeds.
 * No software decode, YUV plane upload, or external game-data writes. */
#include <SDL.h>
#include <stdint.h>
#ifdef __vita__
#include <psp2/avplayer.h>
#include <psp2/gxm.h>
#include <psp2/sysmodule.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/io/fcntl.h>
#include <malloc.h>
#include <stdatomic.h>
#include <string.h>
#include <stdlib.h>

/* Present in the SDK import library, not yet declared in avplayer.h. */
extern int sceAvPlayerStreamCount(SceAvPlayerHandle handle);
extern int sceAvPlayerEnableStream(SceAvPlayerHandle handle, uint32_t id);
extern int bg_vita_gxm_ready(SDL_Renderer *renderer);
extern int bg_vita_gxm_draw(SDL_Renderer *, SDL_Texture *, const void *, unsigned, unsigned);
extern void bg_vita_gxm_finish(SDL_Renderer *renderer);
#define BG_VIDEO_BUDGET (24u * 1024u * 1024u)
#define BG_VIDEO_ALIGNMENT (1024u * 1024u)
#define BG_VIDEO_SLOTS 96
#define BG_VIDEO_TIMEOUT 5000u

typedef struct {
    void *pointer;
    uint32_t bytes;
    SceUID block;
    int occupied, texture, mapped;
} MovieAllocation;
typedef struct {
    SceAvPlayerHandle handle; /* zero is the null handle, NOT a signed test */
    SDL_mutex *memory_lock, *io_lock;
    MovieAllocation allocations[BG_VIDEO_SLOTS];
    uint32_t bytes, opened, last_frame, poll_at;
    uint64_t last_timestamp;
    SceUID fd;
    uint64_t length;
    atomic_int ready, error;
    int module_owned, started, kind, poisoned, valid;
    SDL_Texture *proxy, *cached;
    SDL_Renderer *renderer;
    unsigned frame_height;
    const char *path, *stage;
    int status;
} TitleMovie;
static TitleMovie movie = {.fd = -1, .kind = -1};
static unsigned failed;
static int reject_at(TitleMovie *m, int line) {
    int expected = 0;
    atomic_compare_exchange_strong(&m->error, &expected, line);
    return -1;
}
#define reject(m) reject_at((m), __LINE__)
static int free_slot(TitleMovie *m, MovieAllocation *a) {
    if (a->texture) {
        if (a->mapped) {
            if (sceGxmUnmapMemory(a->pointer) < 0) return reject(m);
            a->mapped = 0;
        }
        if (sceKernelFreeMemBlock(a->block) < 0) return reject(m);
    } else free(a->pointer);
    m->bytes -= a->bytes;
    memset(a, 0, sizeof(*a));
    return 0;
}
static void *allocate(TitleMovie *m, uint32_t alignment, uint32_t size, int texture) {
    if (!size || !alignment || (alignment & (alignment - 1)) || alignment > BG_VIDEO_ALIGNMENT
        || size > BG_VIDEO_BUDGET) { reject(m); return NULL; }
    if (alignment < sizeof(void *)) alignment = sizeof(void *);
    uint32_t charge = texture ? (size + BG_VIDEO_ALIGNMENT - 1) & ~(BG_VIDEO_ALIGNMENT - 1)
                              : size + alignment - 1;
    if (SDL_LockMutex(m->memory_lock) < 0) { reject(m); return NULL; }
    MovieAllocation *slot = NULL;
    for (unsigned i = 0; i < BG_VIDEO_SLOTS; ++i)
        if (!m->allocations[i].occupied) { slot = &m->allocations[i]; break; }
    void *pointer = NULL;
    if (!slot || charge > BG_VIDEO_BUDGET - m->bytes) reject(m);
    else if (!texture) {
        pointer = memalign(alignment, size);
        if (pointer) *slot = (MovieAllocation){pointer, charge, -1, 1, 0, 0};
        else reject(m);
    } else {
        SceUID block = sceKernelAllocMemBlock("BG title decoder", SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW, charge, NULL);
        if (block < 0) reject(m);
        else {
            *slot = (MovieAllocation){NULL, charge, block, 1, 1, 0};
            if (sceKernelGetMemBlockBase(block, &pointer) < 0 || !pointer
                || ((uintptr_t)pointer & (alignment - 1))
                || sceGxmMapMemory(pointer, charge, SCE_GXM_MEMORY_ATTRIB_RW) < 0) {
                reject(m);
                /* Preserve failed cleanup in the allocation table for Close. */
                if (sceKernelFreeMemBlock(block) >= 0) memset(slot, 0, sizeof(*slot));
                pointer = NULL;
            } else { slot->pointer = pointer; slot->mapped = 1; }
        }
    }
    if (slot && slot->occupied) m->bytes += charge;
    SDL_UnlockMutex(m->memory_lock);
    return pointer;
}
static void release(TitleMovie *m, void *pointer, int texture) {
    if (!pointer) return;
    if (SDL_LockMutex(m->memory_lock) < 0) { reject(m); return; }
    unsigned i;
    for (i = 0; i < BG_VIDEO_SLOTS; ++i) {
        MovieAllocation *a = &m->allocations[i];
        if (a->occupied && a->pointer == pointer) {
            if (a->texture != texture) reject(m);
            else free_slot(m, a);
            break;
        }
    }
    if (i == BG_VIDEO_SLOTS) reject(m);
    SDL_UnlockMutex(m->memory_lock);
}
static void *alloc_cpu(void *m, uint32_t a, uint32_t n) { return allocate(m, a, n, 0); }
static void *alloc_gpu(void *m, uint32_t a, uint32_t n) { return allocate(m, a, n, 1); }
static void free_cpu(void *m, void *p) { release(m, p, 0); }
static void free_gpu(void *m, void *p) { release(m, p, 1); }
static int io_open(void *arg, const char *path) {
    TitleMovie *m = arg;
    if (!path || strcmp(path, m->path) || SDL_LockMutex(m->io_lock) < 0) return reject(m);
    int rc = -1;
    if (m->fd < 0) {
        m->fd = sceIoOpen(path, SCE_O_RDONLY, 0);
        if (m->fd >= 0) {
            SceOff size = sceIoLseek(m->fd, 0, SCE_SEEK_END);
            if (size >= 16 && size <= 16 * 1024 * 1024) { m->length = (uint64_t)size; rc = 0; }
        }
    }
    SDL_UnlockMutex(m->io_lock);
    return rc < 0 ? reject(m) : 0;
}
static int io_close(void *arg) {
    TitleMovie *m = arg;
    if (SDL_LockMutex(m->io_lock) < 0) return reject(m);
    int rc = m->fd >= 0 ? sceIoClose(m->fd) : 0;
    if (rc >= 0) m->fd = -1;
    SDL_UnlockMutex(m->io_lock);
    return rc < 0 ? reject(m) : 0;
}
static uint64_t io_size(void *arg) {
    TitleMovie *m = arg;
    if (SDL_LockMutex(m->io_lock) < 0) { reject(m); return 0; }
    uint64_t n = m->length;
    SDL_UnlockMutex(m->io_lock);
    return n;
}
static int io_read(void *arg, uint8_t *buffer, uint64_t offset, uint32_t length) {
    TitleMovie *m = arg;
    if (!buffer || SDL_LockMutex(m->io_lock) < 0) return reject(m);
    int rc = -1;
    if (m->fd >= 0 && offset <= m->length) {
        uint64_t remaining = m->length - offset;
        if (length > remaining) length = (uint32_t)remaining;
        rc = length ? sceIoPread(m->fd, buffer, length, (SceOff)offset) : 0;
    }
    SDL_UnlockMutex(m->io_lock);
    return rc < 0 ? reject(m) : rc;
}
static void event(void *arg, int32_t id, int32_t source, void *data) {
    TitleMovie *m = arg;
    (void)source; (void)data; /* No undocumented event payload dereferences. */
    if (id == 2) atomic_store(&m->ready, 1);
    if (id < 0) reject(m);
}
/* Returned frames must be inside a still-owned, GPU-mapped allocation. */
static int owns_frame(TitleMovie *m, const void *p, unsigned height) {
    if (!p || ((uintptr_t)p & 63) || (height != 540 && height != 544)) return 0;
    if (SDL_LockMutex(m->memory_lock) < 0) return 0;
    size_t need = 960u * height * 3u / 2u;
    int found = 0;
    for (unsigned i = 0; i < BG_VIDEO_SLOTS; ++i) {
        MovieAllocation *a = &m->allocations[i];
        uintptr_t offset = (uintptr_t)p - (uintptr_t)a->pointer;
        if (a->occupied && a->texture && a->mapped && offset <= a->bytes
            && need <= a->bytes - offset) { found = 1; break; }
    }
    SDL_UnlockMutex(m->memory_lock);
    return found;
}
void bg_movie_stop(void) {
    TitleMovie *m = &movie;
    if (m->kind < 0 || m->poisoned) return;
    if (m->renderer) bg_vita_gxm_finish(m->renderer);
    SDL_DestroyTexture(m->proxy); SDL_DestroyTexture(m->cached);
    m->proxy = m->cached = NULL; m->renderer = NULL;
    if (m->handle) {
        int rc = sceAvPlayerClose(m->handle);
        if (rc < 0) {
            /* Never free callback owners on failed Close. One bounded retained
             * player until process exit is safer than use-after-free/retry churn. */
            m->poisoned = 1; failed = 3;
            SDL_LogWarn(SDL_LOG_CATEGORY_APPLICATION, "Title video Close failed: %08x; video disabled", (unsigned)rc);
            return;
        }
        m->handle = 0;
    }
    int clean = 1;
    if (m->io_lock && io_close(m) < 0) clean = 0;
    if (m->memory_lock) {
        if (SDL_LockMutex(m->memory_lock) < 0) clean = 0;
        else {
            for (unsigned i = 0; i < BG_VIDEO_SLOTS; ++i)
                if (m->allocations[i].occupied && free_slot(m, &m->allocations[i]) < 0) clean = 0;
            SDL_UnlockMutex(m->memory_lock);
        }
    }
    if (m->module_owned && clean) {
        if (sceSysmoduleUnloadModule(SCE_SYSMODULE_AVPLAYER) < 0) clean = 0;
    }
    if (!clean) { m->poisoned = 1; failed = 3; return; }
    SDL_DestroyMutex(m->memory_lock); SDL_DestroyMutex(m->io_lock);
    memset(m, 0, sizeof(*m)); m->fd = -1; m->kind = -1;
}
static int fail_movie_at(int line) {
    int kind = movie.kind;
    if (kind >= 0) failed |= 1u << kind;
    SDL_LogWarn(SDL_LOG_CATEGORY_APPLICATION,
        "Title video fallback: variant=%d stage=%s status=%08x callback_line=%d owner_line=%d bytes=%u SDL=%s",
        kind, movie.stage ? movie.stage : "unknown", (unsigned)movie.status,
        atomic_load(&movie.error), line, movie.bytes, SDL_GetError());
    bg_movie_stop();
    return 0;
}
#define fail_movie() fail_movie_at(__LINE__)
static int open_movie(SDL_Renderer *r, int kind) {
    TitleMovie *m = &movie;
    m->kind = kind; m->renderer = r;
    m->path = kind ? "app0:/thanks/title-eclipse.mp4" : "app0:/thanks/title-normal.mp4";
    atomic_init(&m->ready, 0); atomic_init(&m->error, 0);
    m->memory_lock = SDL_CreateMutex(); m->io_lock = SDL_CreateMutex();
    if (!m->memory_lock || !m->io_lock || !bg_vita_gxm_ready(r)) return -1;
    m->stage = "module";
    int status = sceSysmoduleIsLoaded(SCE_SYSMODULE_AVPLAYER);
    if (status == (int)SCE_SYSMODULE_ERROR_UNLOADED) {
        if (sceSysmoduleLoadModule(SCE_SYSMODULE_AVPLAYER) < 0) return -1;
        m->module_owned = 1;
    } else if (status < 0) return -1;
    SceAvPlayerInitData init;
    memset(&init, 0, sizeof(init));
    init.memoryReplacement = (SceAvPlayerMemReplacement){m, alloc_cpu, free_cpu, alloc_gpu, free_gpu};
    init.fileReplacement = (SceAvPlayerFileReplacement){m, io_open, io_close, io_read, io_size};
    init.eventReplacement = (SceAvPlayerEventReplacement){m, event};
    init.basePriority = 0xA0; init.numOutputVideoFrameBuffers = 5;
    init.autoStart = SCE_FALSE; init.defaultLanguage = "eng";
    m->opened = m->last_frame = SDL_GetTicks();
    m->stage = "init";
    m->handle = sceAvPlayerInit(&init);
    if (!m->handle || atomic_load(&m->error)) return -1;
    m->stage = "add-source";
    m->status = sceAvPlayerAddSource(m->handle, m->path);
    if (m->status < 0) return -1;
    m->stage = "wait-ready";
    return 0;
}
static int start_movie(TitleMovie *m) {
    m->stage = "stream-count";
    int count = sceAvPlayerStreamCount(m->handle), video = -1;
    m->status = count;
    if (count <= 0 || count > 8) return -1;
    for (int i = 0; i < count; ++i) {
        SceAvPlayerStreamInfo info;
        memset(&info, 0, sizeof(info));
        m->stage = "stream-info";
        m->status = sceAvPlayerGetStreamInfo(m->handle, (uint32_t)i, &info);
        if (m->status < 0) return -1;
        SDL_LogInfo(SDL_LOG_CATEGORY_APPLICATION, "Title stream: id=%d type=%u size=%ux%u", i,
                    info.type, info.details.video.width, info.details.video.height);
        /* These private assets are silent. Never select an audio stream or
         * let a replacement clip take ownership of the title BGM device. */
        if (info.type != SCE_AVPLAYER_VIDEO || video >= 0 || info.details.video.width != 960
            || (info.details.video.height != 540 && info.details.video.height != 544)) return -1;
        video = i;
    }
    if (video < 0) return -1;
    m->stage = "enable-stream";
    m->status = sceAvPlayerEnableStream(m->handle, (uint32_t)video);
    if (m->status < 0) return -1;
    m->stage = "set-looping";
    m->status = sceAvPlayerSetLooping(m->handle, SCE_TRUE);
    if (m->status < 0) return -1;
    m->stage = "start";
    m->status = sceAvPlayerStart(m->handle);
    if (m->status < 0) return -1;
    m->stage = "get-frame";
    m->started = 1; m->last_frame = SDL_GetTicks();
    return 0;
}
int bg_movie_draw(SDL_Renderer *r, int kind) {
    if (kind < 0 || kind > 1) { bg_movie_stop(); return 0; }
    if (movie.kind != kind) bg_movie_stop();
    if (movie.poisoned || (failed & (1u << kind))) return 0;
    if (movie.kind != kind) {
        if (open_movie(r, kind) < 0) return fail_movie();
    }
    TitleMovie *m = &movie;
    uint32_t now = SDL_GetTicks();
    if (atomic_load(&m->error)) return fail_movie();
    if (!m->started) {
        if (now - m->opened >= BG_VIDEO_TIMEOUT) return fail_movie();
        if (!atomic_load(&m->ready)) return 0;
        if (start_movie(m) < 0) return fail_movie();
        /* Start can block briefly while decoder resources are created. Its
         * last_frame is newer than this call's pre-Start `now`. Refresh it
         * before unsigned timeout arithmetic, including across tick wrap. */
        now = SDL_GetTicks();
    }
    /* AvPlayer timestamps pace output; the extra poll cap avoids excessive
     * decoder IPC on UI frames. No sleeps, busy loops, or CPU frame uploads. */
    if (!m->valid || now - m->poll_at >= 20) {
        m->poll_at = now;
        SceAvPlayerFrameInfo frame;
        memset(&frame, 0, sizeof(frame));
        if (sceAvPlayerGetVideoData(m->handle, &frame)) {
            unsigned height = frame.details.video.height;
            if (frame.details.video.width != 960 || !owns_frame(m, frame.pData, height)) return fail_movie();
            if (m->proxy && m->frame_height != height) return fail_movie();
            if (!m->proxy) {
                m->frame_height = height;
                m->proxy = SDL_CreateTexture(r, SDL_PIXELFORMAT_ABGR8888, SDL_TEXTUREACCESS_STATIC, 960, (int)height);
                m->cached = SDL_CreateTexture(r, SDL_PIXELFORMAT_ABGR8888, SDL_TEXTUREACCESS_TARGET, 960, 544);
                if (!m->proxy || !m->cached) return fail_movie();
                SDL_SetTextureBlendMode(m->proxy, SDL_BLENDMODE_NONE);
                SDL_SetTextureBlendMode(m->cached, SDL_BLENDMODE_NONE);
                SDL_SetTextureScaleMode(m->proxy, SDL_ScaleModeLinear);
            }
            m->stage = "gxm-frame";
            SDL_Texture *previous = SDL_GetRenderTarget(r);
            if (SDL_SetRenderTarget(r, m->cached) < 0) return fail_movie();
            int rc = bg_vita_gxm_draw(r, m->proxy, frame.pData, 960, height);
            int restored = SDL_SetRenderTarget(r, previous);
            if (rc < 0 || restored < 0) return fail_movie();
            if (!m->valid) SDL_LogInfo(SDL_LOG_CATEGORY_APPLICATION,
                "Title video active: variant=%d frame=%ux%u pts=%llu bytes=%u (AvPlayer/GXM)",
                kind, frame.details.video.width, height, (unsigned long long)frame.timeStamp, m->bytes);
            else if (frame.timeStamp < m->last_timestamp) SDL_LogInfo(SDL_LOG_CATEGORY_APPLICATION,
                "Title video loop: variant=%d pts=%llu->%llu", kind,
                (unsigned long long)m->last_timestamp, (unsigned long long)frame.timeStamp);
            m->last_timestamp = frame.timeStamp;
            m->stage = "get-frame";
            m->valid = 1; m->last_frame = now;
        }
    }
    if (now - m->last_frame >= BG_VIDEO_TIMEOUT) return fail_movie();
    if (!m->valid) return 0;
    return SDL_RenderCopy(r, m->cached, NULL, NULL) >= 0 ? 1 : fail_movie();
}
#else
/* Desktop keeps the existing static/procedural title; no software fallback. */
int bg_movie_draw(SDL_Renderer *r, int kind) { (void)r; (void)kind; return 0; }
void bg_movie_stop(void) {}
#endif
