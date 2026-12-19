/* Deterministic host simulation. Does NOT validate firmware/GPU/codec behavior. */
#define __vita__ 1
#include <SDL.h>
#include <assert.h>
#include <string.h>
#include <stdlib.h>
#include <malloc.h>
static uint32_t mock_ticks = 100;
#define SDL_GetTicks() mock_ticks
#include "../../native/platform/title_video.c"

static SceAvPlayerInitData sdk;
static void *blocks[128], *frame_pointer, *cpu_pointer;
static int initialized, closed, starts, frames, draws, finishes, next_block = 1, live_blocks;
static int close_error, init_error, source_error, emit_frame, bad_frame, bad_stream, ready_on_open;
static int width = 960, height = 540, module_loaded;
static uint32_t start_delay;
static SDL_Renderer *renderer;
static const SceAvPlayerHandle test_handle = (SceAvPlayerHandle)0x840010a0u;
int sceGxmUnmapMemory(void *p) { assert(p); return 0; }
int sceKernelFreeMemBlock(SceUID id) { assert(blocks[id]); free(blocks[id]); blocks[id]=NULL; live_blocks--; return 0; }
SceUID sceKernelAllocMemBlock(const char *n,int t,uint32_t size,void *o) {
    (void)n;(void)t;(void)o;
    assert(next_block < 128);
    blocks[next_block] = memalign(BG_VIDEO_ALIGNMENT, size);
    assert(blocks[next_block]); live_blocks++;
    return next_block++;
}
int sceKernelGetMemBlockBase(SceUID id,void **p) { *p=blocks[id]; return 0; }
int sceGxmMapMemory(void *p,uint32_t n,int a) { (void)n;(void)a; assert(p); return 0; }
SceUID sceIoOpen(const char *p,int f,int m) { (void)f;(void)m; assert(strstr(p,"app0:/thanks/title-")); return 10; }
SceOff sceIoLseek(SceUID id,SceOff o,int w) { (void)o;(void)w; assert(id==10); return 1000; }
int sceIoClose(SceUID id) { assert(id==10); return 0; }
int sceIoPread(SceUID id,void *p,size_t n,SceOff o) { assert(id==10); assert(o+(SceOff)n<=1000); memset(p,0,n); return (int)n; }
int sceSysmoduleIsLoaded(int m) { (void)m; return module_loaded ? 0 : SCE_SYSMODULE_ERROR_UNLOADED; }
int sceSysmoduleLoadModule(int m) { (void)m; module_loaded=1; return 0; }
int sceSysmoduleUnloadModule(int m) { (void)m; module_loaded=0; return 0; }
SceAvPlayerHandle sceAvPlayerInit(SceAvPlayerInitData *i) {
    initialized++; sdk=*i;
    assert(!i->autoStart && i->numOutputVideoFrameBuffers==5);
    cpu_pointer=i->memoryReplacement.allocate(i->memoryReplacement.objectPointer,64,1024);
    frame_pointer=i->memoryReplacement.allocateTexture(i->memoryReplacement.objectPointer,64,960*544*3/2);
    assert(cpu_pointer && frame_pointer);
    return init_error ? 0 : test_handle;
}
int sceAvPlayerClose(SceAvPlayerHandle h) {
    assert(h==test_handle); closed++;
    if(close_error) return -1;
    sdk.memoryReplacement.deallocateTexture(sdk.memoryReplacement.objectPointer,frame_pointer);
    sdk.memoryReplacement.deallocate(sdk.memoryReplacement.objectPointer,cpu_pointer);
    assert(sdk.fileReplacement.close(sdk.fileReplacement.objectPointer)==0);
    return 0;
}
int sceAvPlayerAddSource(SceAvPlayerHandle h,const char *p) {
    assert(h==test_handle);
    if(source_error) return -1;
    assert(sdk.fileReplacement.open(sdk.fileReplacement.objectPointer,p)==0);
    if(ready_on_open) sdk.eventReplacement.eventCallback(sdk.eventReplacement.objectPointer,2,0,NULL);
    return 0;
}
int sceAvPlayerStreamCount(SceAvPlayerHandle h) { assert(h==test_handle); return 1; }
int sceAvPlayerGetStreamInfo(SceAvPlayerHandle h,uint32_t id,SceAvPlayerStreamInfo *s) {
    assert(h==test_handle && id==0);
    s->type=bad_stream?1:SCE_AVPLAYER_VIDEO; s->details.video.width=(uint32_t)width; s->details.video.height=(uint32_t)height; return 0;
}
int sceAvPlayerEnableStream(SceAvPlayerHandle h,uint32_t id) { assert(h==test_handle && id==0); return 0; }
int sceAvPlayerSetLooping(SceAvPlayerHandle h,int loop) { assert(h==test_handle && loop); return 0; }
int sceAvPlayerStart(SceAvPlayerHandle h) { assert(h==test_handle); starts++; mock_ticks+=start_delay; return 0; }
int sceAvPlayerGetVideoData(SceAvPlayerHandle h,SceAvPlayerFrameInfo *f) {
    assert(h==test_handle); frames++;
    if(!emit_frame) return 0;
    f->pData=bad_frame?(void *)0x4000:frame_pointer; f->details.video.width=(uint32_t)width; f->details.video.height=(uint32_t)height; return 1;
}
int bg_vita_gxm_ready(SDL_Renderer *r) { return r==renderer; }
int bg_vita_gxm_draw(SDL_Renderer *r,SDL_Texture *t,const void *p,unsigned w,unsigned h) {
    uint32_t format = 0;
    assert(SDL_QueryTexture(t, &format, NULL, NULL, NULL) == 0);
    /* GXM supports ABGR8888, NOT RGBA8888. Unsupported SDL formats create
     * wrapper textures with NULL driverdata, unsafe for native descriptor use. */
    assert(format == SDL_PIXELFORMAT_ABGR8888);
    assert(r==renderer && t && p==frame_pointer && w==960 && (h==540 || h==544)); draws++; return 0;
}
void bg_vita_gxm_finish(SDL_Renderer *r) { assert(r==renderer); finishes++; }
static void reset(void) {
    close_error=0; movie.poisoned=0; bg_movie_stop();
    assert(!live_blocks && movie.kind==-1 && !movie.bytes && !module_loaded);
    failed=0; initialized=closed=starts=frames=draws=finishes=0;
    init_error=source_error=emit_frame=bad_frame=bad_stream=ready_on_open=0;
    width=960;height=540;mock_ticks=100;start_delay=0;
}
int main(void) {
    SDL_SetHint(SDL_HINT_VIDEODRIVER,"dummy"); assert(SDL_Init(SDL_INIT_VIDEO)==0);
    SDL_Window *window=SDL_CreateWindow("mock",0,0,960,544,0); assert(window);
    renderer=SDL_CreateRenderer(window,-1,SDL_RENDERER_SOFTWARE|SDL_RENDERER_TARGETTEXTURE);assert(renderer);
    /* Asynchronous READY, high-bit valid handle, cached GPU refresh, stop. */
    reset(); assert(!bg_movie_draw(renderer,0) && initialized==1 && !starts);
    assert(!bg_movie_draw(renderer,0) && initialized==1);
    sdk.eventReplacement.eventCallback(sdk.eventReplacement.objectPointer,2,0,NULL);
    sdk.eventReplacement.eventCallback(sdk.eventReplacement.objectPointer,3,0,NULL);
    emit_frame=1;assert(bg_movie_draw(renderer,0) && starts==1 && draws==1);
    for(int i=0;i<10;i++) assert(bg_movie_draw(renderer,0));
    assert(draws==1 && frames==1); mock_ticks+=21;emit_frame=0;
    assert(bg_movie_draw(renderer,0) && draws==1 && frames==2);
    assert(!bg_movie_draw(renderer,-1));assert(closed==1 && finishes==1 && !live_blocks);
    /* Real decoder Start takes time, and the first frame is asynchronous.
     * A pre-Start timestamp minus post-Start last_frame must NOT wrap and
     * disable video immediately. Exercise normal and wrapping tick counters. */
    for(int wrap=0;wrap<2;wrap++) {
        reset();ready_on_open=1;start_delay=37;
        mock_ticks=wrap ? UINT32_MAX-10u : 100u;
        assert(!bg_movie_draw(renderer,0));
        assert(movie.started && movie.kind==0 && !failed && closed==0);
        mock_ticks+=40;emit_frame=1;
        assert(bg_movie_draw(renderer,0) && starts==1 && draws==1);
    }
    /* Switch variant, including when the requested variant previously failed. */
    reset(); ready_on_open=emit_frame=1; assert(bg_movie_draw(renderer,0));
    assert(bg_movie_draw(renderer,1) && closed==1 && initialized==2);
    failed|=1;assert(!bg_movie_draw(renderer,0) && closed==2 && !live_blocks);
    /* Startup and playback stalls use a timeout and never reopen per frame. */
    reset();assert(!bg_movie_draw(renderer,0));mock_ticks+=BG_VIDEO_TIMEOUT;
    assert(!bg_movie_draw(renderer,0) && closed==1 && !live_blocks);
    for(int i=0;i<10;i++)assert(!bg_movie_draw(renderer,0));assert(initialized==1);
    reset(); ready_on_open=emit_frame=1;assert(bg_movie_draw(renderer,1));
    emit_frame=0;mock_ticks+=BG_VIDEO_TIMEOUT;assert(!bg_movie_draw(renderer,1) && closed==1 && !live_blocks);
    /* Source, init, stream and foreign-frame failures remain bounded. */
    reset();source_error=1;assert(!bg_movie_draw(renderer,0) && closed==1 && !live_blocks);
    reset();init_error=1;assert(!bg_movie_draw(renderer,0) && closed==0 && !live_blocks);
    reset();ready_on_open=1;bad_stream=1;assert(!bg_movie_draw(renderer,0) && !starts && !live_blocks);
    reset();ready_on_open=emit_frame=bad_frame=1;assert(!bg_movie_draw(renderer,0) && !draws && !live_blocks);
    reset();height=544;ready_on_open=emit_frame=1;assert(bg_movie_draw(renderer,0));
    /* Close failure retains ALL callbacks and decoder memory; no reopen. */
    close_error=1;bg_movie_stop();assert(movie.poisoned && live_blocks==1 && movie.handle==test_handle);
    assert(movie.memory_lock && movie.io_lock && movie.bytes>0);
    for(int i=0;i<10;i++) { assert(!bg_movie_draw(renderer,i%2)); bg_movie_stop(); }
    assert(closed==1 && initialized==1 && live_blocks==1);
    reset();
    /* Allocator budget includes alignment. Reject invalid alignment/huge requests. */
    ready_on_open=0;assert(!bg_movie_draw(renderer,0));
    assert(!allocate(&movie,3,64,0)); assert(!allocate(&movie,64,BG_VIDEO_BUDGET+1,1));
    void *large=allocate(&movie,64,22*1024*1024,1);assert(large);
    assert(!allocate(&movie,64,2*1024*1024,1));
    assert(movie.bytes<=BG_VIDEO_BUDGET);assert(!owns_frame(&movie,(void *)0x4000,540));
    release(&movie,large,1); reset();
    /* Positional reads clamp at EOF and reject out-of-range requests. */
    assert(!bg_movie_draw(renderer,0)); uint8_t data[32];
    assert(io_read(&movie,data,990,32)==10);assert(io_read(&movie,data,1000,32)==0);
    assert(io_read(&movie,data,1001,32)<0);reset();
    SDL_DestroyRenderer(renderer);SDL_DestroyWindow(window);SDL_Quit();
    puts("Title-video mocked lifecycle, budgets, failures, caching and I/O: PASS (not device validation)");return 0;
}
