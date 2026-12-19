/* Compile the real descriptor wrapper against deterministic mock SDL/GXM types.
 * This does not emulate texture pixels, GXM firmware, or SDL private ABI. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#define SDL_PIXELFORMAT_ABGR8888 1
#define SCE_GXM_TEXTURE_FORMAT_YVU420P2_CSC1 2
#define SCE_GXM_TEXTURE_FILTER_LINEAR 3
#define SCE_GXM_YUV_PROFILE_BT709_STANDARD 4
typedef struct SDL_Renderer SDL_Renderer;
typedef struct SDL_Texture SDL_Texture;
typedef struct { int x,y,w,h; } SDL_Rect;
typedef struct { const void *pointer; unsigned width,height,format; } SceGxmTexture;
typedef struct { SceGxmTexture gxm_tex; } MockTexture;
typedef struct { MockTexture *tex; } VITA_GXM_TextureData;
typedef struct { void *gxm_context; } VITA_GXM_RenderData;
struct SDL_Renderer { int (*RunCommandQueue)(void); void *driverdata; };
struct SDL_Texture { SDL_Renderer *renderer; int w,h; SDL_Texture *native; void *driverdata; int format; };
static int VITA_GXM_RunCommandQueue(void) { return 0; }
static int copied,flushed,finished,swapped,copy_error,flush_error,profile_error;
static const void *frame_pointer=(void *)0x10000;
static VITA_GXM_TextureData *native;
static SDL_Renderer *current;
static int SDL_RenderFlush(SDL_Renderer *r) {
    assert(r==current);flushed++;
    if(copied) { assert(native->tex->gxm_tex.pointer==frame_pointer);swapped++; }
    return flush_error && copied ? -1 : 0;
}
static int sceGxmTextureInitLinear(SceGxmTexture *t,const void *p,unsigned f,unsigned w,unsigned h,int m) {
    assert(m==0);*t=(SceGxmTexture){p,w,h,f};return 0;
}
static int sceGxmTextureValidate(const SceGxmTexture *t) { assert(t->pointer==frame_pointer);return 0; }
static void sceGxmTextureSetMinFilter(SceGxmTexture *t,int f) { (void)t;assert(f==3); }
static void sceGxmTextureSetMagFilter(SceGxmTexture *t,int f) { (void)t;assert(f==3); }
static int sceGxmSetYuvProfile(void *context,int n,int p) { assert(context && n==1 && p==4);return profile_error?-1:0; }
static int SDL_RenderCopy(SDL_Renderer *r,SDL_Texture *t,const SDL_Rect *s,const SDL_Rect *d) {
    assert(r==current && t->driverdata==native);
    assert(s->x==0 && s->y==0 && s->w==960 && s->h==540);
    assert(d->x==0 && d->y==0 && d->w==960 && d->h==544);
    assert(native->tex->gxm_tex.pointer==frame_pointer);copied++;return copy_error?-1:0;
}
static void sceGxmFinish(void *context) { assert(context);finished++; }
#include "../../native/platform/title_gxm.inc"
int main(void) {
    VITA_GXM_RenderData data={.gxm_context=(void *)0x20000};
    SDL_Renderer renderer={VITA_GXM_RunCommandQueue,&data};current=&renderer;
    const SceGxmTexture original={(void *)0x30000,960,540,1};
    MockTexture storage={original};VITA_GXM_TextureData driver={&storage};native=&driver;
    SDL_Texture texture={&renderer,960,540,NULL,&driver,SDL_PIXELFORMAT_ABGR8888};
    assert(!bg_vita_gxm_ready(NULL));assert(bg_vita_gxm_ready(&renderer));
    assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)==0);
    assert(copied==1 && flushed==2 && finished==1 && swapped==1);
    assert(storage.gxm_tex.pointer==original.pointer);
    for(int fail=0;fail<2;fail++) {
        copied=flushed=finished=swapped=0;copy_error=fail==0;flush_error=fail==1;
        assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);
        assert(storage.gxm_tex.pointer==original.pointer && finished==1 && swapped==1);
    }
    copied=flushed=finished=swapped=copy_error=flush_error=0;profile_error=1;
    assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);
    assert(storage.gxm_tex.pointer==original.pointer && !copied && !finished);profile_error=0;
    assert(bg_vita_gxm_draw(&renderer,NULL,frame_pointer,960,540)<0);
    assert(bg_vita_gxm_draw(&renderer,&texture,(void *)0x10001,960,540)<0);
    assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,1920,540)<0);
    assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,541)<0);
    texture.native=&texture;assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);texture.native=NULL;
    texture.driverdata=NULL;assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);texture.driverdata=&driver;
    driver.tex=NULL;assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);driver.tex=&storage;
    texture.format=999;assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);texture.format=1;
    renderer.RunCommandQueue=NULL;assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,540)<0);renderer.RunCommandQueue=VITA_GXM_RunCommandQueue;
    copied=flushed=finished=swapped=0;texture.h=544;
    assert(bg_vita_gxm_draw(&renderer,&texture,frame_pointer,960,544)==0);
    assert(storage.gxm_tex.pointer==original.pointer && finished==1);
    copied=0;bg_vita_gxm_finish(&renderer);assert(finished==2);
    puts("GXM wrapper mocked guards, crop, descriptor restoration, GPU finish: PASS (not device validation)");
    return 0;
}
