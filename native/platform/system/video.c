/* Actual native AvPlayer owner. UI-thread controls; decoder callbacks use
 * bounded pthread-protected memory/file replacements. No SDL or CPU pixels. */
#include <psp2/avplayer.h>
#include <psp2/gxm.h>
#include <psp2/sysmodule.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/io/fcntl.h>
#include <pthread.h>
#include <malloc.h>
#include <stdatomic.h>
#include <string.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdio.h>
#include "video.h"
extern int sceAvPlayerStreamCount(SceAvPlayerHandle handle);
extern int sceAvPlayerEnableStream(SceAvPlayerHandle handle,uint32_t id);
#define BG_VIDEO_BUDGET (24u*1024u*1024u)
#define BG_VIDEO_ALIGNMENT (1024u*1024u)
#define BG_VIDEO_SLOTS 96
#define BG_VIDEO_TIMEOUT 5000u
typedef struct {void *pointer;uint32_t bytes;SceUID block;int occupied,texture,mapped;unsigned pins;int release_pending;} MovieAllocation;
struct NgVideo {
 SceAvPlayerHandle handle;
 pthread_mutex_t memory_lock,io_lock;
 int memory_initialized,io_initialized;
 MovieAllocation allocations[BG_VIDEO_SLOTS];
 MovieAllocation *borrowed;
 uint32_t bytes,opened,last_frame,poll_at;
 uint64_t length;
 SceUID fd;
 atomic_int ready,error;
 int module_owned,started,kind,poisoned,valid,status;
 const char *path,*stage;
 char message[192];
};
static NgVideo *owner;
static uint32_t ticks(void){return (uint32_t)(sceKernelGetProcessTimeWide()/1000u);}
static int reject_at(NgVideo *m, int line) {
    int expected = 0;
    atomic_compare_exchange_strong(&m->error, &expected, line);
    return -1;
}
#define reject(m) reject_at((m), __LINE__)
static int free_slot(NgVideo *m, MovieAllocation *a) {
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
static void *allocate(NgVideo *m, uint32_t alignment, uint32_t size, int texture) {
    if (!size || !alignment || (alignment & (alignment - 1)) || alignment > BG_VIDEO_ALIGNMENT
        || size > BG_VIDEO_BUDGET) { reject(m); return NULL; }
    if (alignment < sizeof(void *)) alignment = sizeof(void *);
    uint32_t charge = texture ? (size + BG_VIDEO_ALIGNMENT - 1) & ~(BG_VIDEO_ALIGNMENT - 1)
                              : size + alignment - 1;
    if (pthread_mutex_lock(&m->memory_lock) != 0) { reject(m); return NULL; }
    MovieAllocation *slot = NULL;
    for (unsigned i = 0; i < BG_VIDEO_SLOTS; ++i)
        if (!m->allocations[i].occupied) { slot = &m->allocations[i]; break; }
    void *pointer = NULL;
    if (!slot || charge > BG_VIDEO_BUDGET - m->bytes) reject(m);
    else if (!texture) {
        pointer = memalign(alignment, size);
        if (pointer) *slot = (MovieAllocation){pointer, charge, -1, 1, 0, 0, 0, 0};
        else reject(m);
    } else {
        SceUID block = sceKernelAllocMemBlock("BG title decoder", SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW, charge, NULL);
        if (block < 0) reject(m);
        else {
            *slot = (MovieAllocation){NULL, charge, block, 1, 1, 0, 0, 0};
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
    pthread_mutex_unlock(&m->memory_lock);
    return pointer;
}
static void release(NgVideo *m, void *pointer, int texture) {
    if (!pointer) return;
    if (pthread_mutex_lock(&m->memory_lock) != 0) { reject(m); return; }
    unsigned i;
    for (i = 0; i < BG_VIDEO_SLOTS; ++i) {
        MovieAllocation *a = &m->allocations[i];
        if (a->occupied && a->pointer == pointer) {
            if (a->texture != texture) reject(m);
            else if(a->pins)a->release_pending=1;
            else free_slot(m, a);
            break;
        }
    }
    if (i == BG_VIDEO_SLOTS) reject(m);
    pthread_mutex_unlock(&m->memory_lock);
}
static void *alloc_cpu(void *m, uint32_t a, uint32_t n) { return allocate(m, a, n, 0); }
static void *alloc_gpu(void *m, uint32_t a, uint32_t n) { return allocate(m, a, n, 1); }
static void free_cpu(void *m, void *p) { release(m, p, 0); }
static void free_gpu(void *m, void *p) { release(m, p, 1); }
static int io_open(void *arg, const char *path) {
    NgVideo *m = arg;
    if (!path || strcmp(path, m->path) || pthread_mutex_lock(&m->io_lock) != 0) return reject(m);
    int rc = -1;
    if (m->fd < 0) {
        m->fd = sceIoOpen(path, SCE_O_RDONLY, 0);
        if (m->fd >= 0) {
            SceOff size = sceIoLseek(m->fd, 0, SCE_SEEK_END);
            if (size >= 16 && size <= 16 * 1024 * 1024) { m->length = (uint64_t)size; rc = 0; }
        }
    }
    pthread_mutex_unlock(&m->io_lock);
    return rc < 0 ? reject(m) : 0;
}
static int io_close(void *arg) {
    NgVideo *m = arg;
    if (pthread_mutex_lock(&m->io_lock) != 0) return reject(m);
    int rc = m->fd >= 0 ? sceIoClose(m->fd) : 0;
    if (rc >= 0) m->fd = -1;
    pthread_mutex_unlock(&m->io_lock);
    return rc < 0 ? reject(m) : 0;
}
static uint64_t io_size(void *arg) {
    NgVideo *m = arg;
    if (pthread_mutex_lock(&m->io_lock) != 0) { reject(m); return 0; }
    uint64_t n = m->length;
    pthread_mutex_unlock(&m->io_lock);
    return n;
}
static int io_read(void *arg, uint8_t *buffer, uint64_t offset, uint32_t length) {
    NgVideo *m = arg;
    if (!buffer || pthread_mutex_lock(&m->io_lock) != 0) return reject(m);
    int rc = -1;
    if (m->fd >= 0 && offset <= m->length) {
        uint64_t remaining = m->length - offset;
        if (length > remaining) length = (uint32_t)remaining;
        rc = length ? sceIoPread(m->fd, buffer, length, (SceOff)offset) : 0;
    }
    pthread_mutex_unlock(&m->io_lock);
    return rc < 0 ? reject(m) : rc;
}
static void event(void *arg, int32_t id, int32_t source, void *data) {
    NgVideo *m = arg;
    (void)source; (void)data; /* No undocumented event payload dereferences. */
    if (id == 2) atomic_store(&m->ready, 1);
    if (id < 0) reject(m);
}
/* Returned frames must be inside a still-owned, GPU-mapped allocation. */
static int owns_frame(NgVideo *m, const void *p, unsigned height) {
    if (!p || ((uintptr_t)p & 63) || (height != 540 && height != 544)) return 0;
    if (pthread_mutex_lock(&m->memory_lock) != 0) return 0;
    size_t need = 960u * height * 3u / 2u;
    int found = 0;
    for (unsigned i = 0; i < BG_VIDEO_SLOTS; ++i) {
        MovieAllocation *a = &m->allocations[i];
        uintptr_t offset = (uintptr_t)p - (uintptr_t)a->pointer;
        if (a->occupied && a->texture && a->mapped && offset <= a->bytes
            && need <= a->bytes - offset && !a->release_pending) { a->pins++; m->borrowed=a; found = 1; break; }
    }
    pthread_mutex_unlock(&m->memory_lock);
    return found;
}
static int start_movie(NgVideo *m) {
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
    m->started = 1; m->last_frame = ticks();
    return 0;
}

const char *ngvideo_error(NgVideo *m){
 if(!m)return "Native player not open";
 uint32_t bytes=0;
 if(m->memory_initialized&&pthread_mutex_lock(&m->memory_lock)==0){bytes=m->bytes;pthread_mutex_unlock(&m->memory_lock);}
 snprintf(m->message,sizeof(m->message),"Video variant=%d stage=%.80s status=%08x callback_line=%d bytes=%u%s",m->kind,m->stage?m->stage:"unknown",(unsigned)m->status,atomic_load(&m->error),bytes,m->poisoned?"; owner retained":"");
 return m->message;
}
int ngvideo_close(NgVideo *m){
 if(!m)return 0;if(m!=owner)return -1;
 if(m->borrowed){m->stage="close-active-frame";m->poisoned=1;return -1;}
 if(m->handle){int rc=sceAvPlayerClose(m->handle);if(rc<0){m->status=rc;m->stage="close";m->poisoned=1;return -1;}m->handle=0;}
 int clean=1;
 if(m->io_initialized&&io_close(m)<0)clean=0;
 if(m->memory_initialized){
  if(pthread_mutex_lock(&m->memory_lock)!=0)clean=0;
  else{for(unsigned i=0;i<BG_VIDEO_SLOTS;i++)if(m->allocations[i].occupied&&free_slot(m,&m->allocations[i])<0)clean=0;pthread_mutex_unlock(&m->memory_lock);}
 }
 if(m->module_owned&&clean){if(sceSysmoduleUnloadModule(SCE_SYSMODULE_AVPLAYER)<0)clean=0;else m->module_owned=0;}
 if(!clean){m->stage="cleanup";m->poisoned=1;return -1;}
 if(m->memory_initialized)pthread_mutex_destroy(&m->memory_lock);
 if(m->io_initialized)pthread_mutex_destroy(&m->io_lock);
 owner=NULL;free(m);return 0;
}
NgVideo *ngvideo_open(int kind,char *error,size_t capacity){
 if(!error||!capacity)return NULL;error[0]=0;
 if(kind<0||kind>1){snprintf(error,capacity,"Invalid native movie kind");return NULL;}
 if(owner){snprintf(error,capacity,"Native movie already owned");return NULL;}
 NgVideo *m=calloc(1,sizeof(*m));if(!m){snprintf(error,capacity,"Allocate native movie");return NULL;}
 owner=m;m->kind=kind;m->fd=-1;m->stage="locks";
 m->path=kind?"app0:/thanks/title-eclipse.mp4":"app0:/thanks/title-normal.mp4";
 atomic_init(&m->ready,0);atomic_init(&m->error,0);
 if(pthread_mutex_init(&m->memory_lock,NULL)!=0)goto bad;m->memory_initialized=1;
 if(pthread_mutex_init(&m->io_lock,NULL)!=0)goto bad;m->io_initialized=1;
 m->stage="module";int status=sceSysmoduleIsLoaded(SCE_SYSMODULE_AVPLAYER);
 if(status==(int)SCE_SYSMODULE_ERROR_UNLOADED){m->status=sceSysmoduleLoadModule(SCE_SYSMODULE_AVPLAYER);if(m->status<0)goto bad;m->module_owned=1;}
 else if(status<0){m->status=status;goto bad;}
 SceAvPlayerInitData init;memset(&init,0,sizeof(init));
 init.memoryReplacement=(SceAvPlayerMemReplacement){m,alloc_cpu,free_cpu,alloc_gpu,free_gpu};
 init.fileReplacement=(SceAvPlayerFileReplacement){m,io_open,io_close,io_read,io_size};
 init.eventReplacement=(SceAvPlayerEventReplacement){m,event};
 init.basePriority=0xA0;init.numOutputVideoFrameBuffers=5;init.autoStart=SCE_FALSE;init.defaultLanguage="eng";
 m->opened=m->last_frame=ticks();m->stage="init";m->handle=sceAvPlayerInit(&init);
 if(!m->handle||atomic_load(&m->error))goto bad;
 m->stage="add-source";m->status=sceAvPlayerAddSource(m->handle,m->path);if(m->status<0)goto bad;
 m->stage="wait-ready";return m;
 bad:snprintf(error,capacity,"%s",ngvideo_error(m));ngvideo_close(m);return NULL;
}
int ngvideo_next(NgVideo *m,NgVideoFrame *out){
 if(!m||m!=owner||!out||m->poisoned)return -1;
 if(m->borrowed){m->stage="next-active-frame";return -1;}
 memset(out,0,sizeof(*out));uint32_t now=ticks();
 if(atomic_load(&m->error))return -1;
 if(!m->started){
  if(now-m->opened>=BG_VIDEO_TIMEOUT){m->stage="ready-timeout";return -1;}
  if(!atomic_load(&m->ready))return 0;
  if(start_movie(m)<0)return -1;now=ticks();
 }
 if(!m->valid||now-m->poll_at>=20){
  m->poll_at=now;SceAvPlayerFrameInfo frame;memset(&frame,0,sizeof(frame));
  if(sceAvPlayerGetVideoData(m->handle,&frame)){
   unsigned height=frame.details.video.height;
   if(frame.details.video.width!=960||!owns_frame(m,frame.pData,height)){m->stage="frame-ownership";return -1;}
   *out=(NgVideoFrame){frame.pData,960,height,(size_t)960*height*3u/2u,frame.timeStamp};
   m->valid=1;m->last_frame=now;return 1;
  }
 }
 if(now-m->last_frame>=BG_VIDEO_TIMEOUT){m->stage="frame-timeout";return -1;}
 return 0;
}

/* Decoder deallocation can arrive on another thread while GXM is sampling.
 * Keep the allocation mapped until the UI-thread frame guard releases it AFTER
 * its GXM finish. Never rely solely on the next GetVideoData call as a fence. */
void ngvideo_release(NgVideo *m){
 if(!m||m!=owner||!m->memory_initialized)return;
 if(pthread_mutex_lock(&m->memory_lock)!=0){reject(m);return;}
 MovieAllocation *a=m->borrowed;m->borrowed=NULL;
 if(a){if(!a->pins)reject(m);else {a->pins--;if(!a->pins&&a->release_pending)free_slot(m,a);}}
 pthread_mutex_unlock(&m->memory_lock);
}
