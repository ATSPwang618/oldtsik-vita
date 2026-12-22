/* Exercise production ownership with real VitaSDK type declarations and fake
 * SDK calls. Host address layout/timing is NOT hardware/firmware validation. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <psp2/gxm.h>
#include <psp2/display.h>
#include <psp2/ctrl.h>
#include <psp2/kernel/sysmem.h>
#include "../native/platform/gxm/device.c"

static int call_count,fail_at,objects,initialized,scene,draws,finished;
static int queue_teardown_failure,display_detach_failure;
static unsigned next_block=1;
static void *blocks[256];
static int mapped[256];
static SceGxmDisplayQueueCallback *callback;
static float uniforms[16];
static unsigned diagnostics;
void bg_native_gxm_log(const char *line){assert(line&&strstr(line,"GXM present="));diagnostics++;}

static int step(void){return ++call_count==fail_at?-19:0;}
static int object(void **out){int rc=step();if(rc<0)return rc;*out=malloc(1);assert(*out);objects++;return 0;}
static int release(void *p){assert(p&&objects>0);free(p);objects--;return 0;}
static void balanced(void){
 assert(!objects&&!initialized&&!scene);
 for(unsigned i=1;i<256;i++)assert(!blocks[i]&&!mapped[i]);
 assert(!atomic_load(&active_device));
}
SceUID sceKernelAllocMemBlock(const char *n,SceKernelMemBlockType type,SceSize bytes,SceKernelAllocMemBlockOpt *opt){
 (void)n;(void)type;assert(!opt&&bytes&&next_block<256);
 if(step()<0)return -19;
 unsigned id=next_block++;blocks[id]=calloc(1,bytes);assert(blocks[id]);return (int)id;
}
int sceKernelGetMemBlockBase(SceUID uid,void **base){
 assert(uid>0&&(unsigned)uid<next_block&&blocks[uid]);int rc=step();if(rc<0)return rc;*base=blocks[uid];return 0;
}
int sceKernelFreeMemBlock(SceUID uid){assert(uid>0&&blocks[uid]&&!mapped[uid]);free(blocks[uid]);blocks[uid]=NULL;return 0;}
static int map(void *base,int kind){
 int rc=step();if(rc<0)return rc;
 for(unsigned i=1;i<next_block;i++)if(blocks[i]==base){assert(!mapped[i]);mapped[i]=kind;return 0;}
 assert(0);return -1;
}
static int unmap(void *base,int kind){
 for(unsigned i=1;i<next_block;i++)if(blocks[i]==base){assert(mapped[i]==kind);mapped[i]=0;return 0;}
 assert(0);return -1;
}
int sceGxmMapMemory(void *b,SceSize n,SceGxmMemoryAttribFlags f){assert(n&&f);return map(b,1);}
int sceGxmMapVertexUsseMemory(void *b,SceSize n,unsigned *o){assert(n);*o=0;return map(b,2);}
int sceGxmMapFragmentUsseMemory(void *b,SceSize n,unsigned *o){assert(n);*o=0;return map(b,3);}
int sceGxmUnmapMemory(void *b){return unmap(b,1);}
int sceGxmUnmapVertexUsseMemory(void *b){return unmap(b,2);}
int sceGxmUnmapFragmentUsseMemory(void *b){return unmap(b,3);}
int sceGxmInitialize(const SceGxmInitializeParams *p){
 int rc=step();if(rc<0)return rc;assert(!initialized&&p->displayQueueMaxPendingCount==2);
 initialized=1;callback=p->displayQueueCallback;return 0;
}
int sceGxmTerminate(void){assert(initialized);initialized=0;return 0;}
int sceGxmCreateContext(const SceGxmContextParams *p,SceGxmContext **out){assert(p->hostMem&&p->fragmentUsseRingBufferMem);return object((void **)out);}
int sceGxmDestroyContext(SceGxmContext *p){assert(!scene);return release(p);}
int sceGxmCreateRenderTarget(const SceGxmRenderTargetParams *p,SceGxmRenderTarget **out){assert(p->width&&p->height&&p->scenesPerFrame);return object((void **)out);}
int sceGxmDestroyRenderTarget(SceGxmRenderTarget *p){return release(p);}
int sceGxmSyncObjectCreate(SceGxmSyncObject **p){return object((void **)p);}
int sceGxmSyncObjectDestroy(SceGxmSyncObject *p){return release(p);}
int sceGxmColorSurfaceInit(SceGxmColorSurface *s,SceGxmColorFormat f,SceGxmColorSurfaceType type,SceGxmColorSurfaceScaleMode scale,SceGxmOutputRegisterSize output,unsigned w,unsigned h,unsigned stride,void *p){
 (void)f;(void)type;(void)scale;(void)output;assert(s&&p&&w&&h&&stride>=w);return step();
}
int sceGxmDepthStencilSurfaceInit(SceGxmDepthStencilSurface *s,SceGxmDepthStencilFormat f,SceGxmDepthStencilSurfaceType type,unsigned stride,void *d,void *st){
 (void)f;(void)type;assert(s&&stride&&d&&!st);return step();
}
int sceGxmShaderPatcherCreate(const SceGxmShaderPatcherParams *p,SceGxmShaderPatcher **out){assert(p->bufferMem&&p->vertexUsseMem&&p->fragmentUsseMem);return object((void **)out);}
int sceGxmShaderPatcherDestroy(SceGxmShaderPatcher *p){return release(p);}
int sceGxmProgramCheck(const SceGxmProgram *p){assert(!memcmp(p,"GXP",3));return step();}
int sceGxmShaderPatcherRegisterProgram(SceGxmShaderPatcher *p,const SceGxmProgram *v,SceGxmShaderPatcherId *out){assert(p&&v);return object((void **)out);}
int sceGxmShaderPatcherUnregisterProgram(SceGxmShaderPatcher *p,SceGxmShaderPatcherId id){assert(p);return release(id);}
const SceGxmProgramParameter *sceGxmProgramFindParameterByName(const SceGxmProgram *p,const char *name){assert(p);if(step()<0)return NULL;return (const SceGxmProgramParameter *)name;}
unsigned sceGxmProgramParameterGetResourceIndex(const SceGxmProgramParameter *p){assert(p);return 0;}
int sceGxmShaderPatcherCreateVertexProgram(SceGxmShaderPatcher *p,SceGxmShaderPatcherId id,const SceGxmVertexAttribute *a,unsigned na,const SceGxmVertexStream *s,unsigned ns,SceGxmVertexProgram **out){
 assert(p&&id&&na==3&&ns==1&&a[2].offset==16&&s->stride==20);return object((void **)out);
}
int sceGxmShaderPatcherCreateFragmentProgram(SceGxmShaderPatcher *p,SceGxmShaderPatcherId id,SceGxmOutputRegisterFormat f,SceGxmMultisampleMode ms,const SceGxmBlendInfo *b,const SceGxmProgram *v,SceGxmFragmentProgram **out){
 (void)f;(void)ms;assert(p&&id&&b&&v);return object((void **)out);
}
int sceGxmShaderPatcherReleaseVertexProgram(SceGxmShaderPatcher *p,SceGxmVertexProgram *v){assert(p);return release(v);}
int sceGxmShaderPatcherReleaseFragmentProgram(SceGxmShaderPatcher *p,SceGxmFragmentProgram *v){assert(p);return release(v);}
int sceGxmTextureValidate(const SceGxmTexture *texture){assert(texture);return step();}
int sceGxmSetYuvProfile(SceGxmContext *context,unsigned profile,SceGxmYuvProfile mode){assert(context&&profile==1&&mode==SCE_GXM_YUV_PROFILE_BT709_STANDARD);return step();}
int sceGxmTextureInitLinear(SceGxmTexture *t,const void *p,SceGxmTextureFormat f,unsigned w,unsigned h,unsigned m){(void)f;assert(t&&p&&w&&h&&!m);return step();}
int sceGxmTextureSetUAddrMode(SceGxmTexture *t,SceGxmTextureAddrMode m){(void)m;assert(t);return step();}
int sceGxmTextureSetVAddrMode(SceGxmTexture *t,SceGxmTextureAddrMode m){(void)m;assert(t);return step();}
int sceGxmTextureSetMinFilter(SceGxmTexture *t,SceGxmTextureFilter f){(void)f;assert(t);return step();}
int sceGxmTextureSetMagFilter(SceGxmTexture *t,SceGxmTextureFilter f){(void)f;assert(t);return step();}
int sceCtrlSetSamplingMode(SceCtrlPadInputMode mode){assert(mode==SCE_CTRL_MODE_ANALOG);return step();}
int sceCtrlPeekBufferPositive(int port,SceCtrlData *d,int count){assert(!port&&count==1);d->buttons=0x4000;return 1;}
int sceDisplaySetFrameBuf(const SceDisplayFrameBuf *p,SceDisplaySetBufSync sync){assert(sync==SCE_DISPLAY_SETBUF_NEXTFRAME);if(p)assert(p->base&&p->width==960&&p->height==544);else if(display_detach_failure)return -19;return step();}
int sceDisplayWaitVblankStart(void){return 0;}
int sceGxmDisplayQueueAddEntry(SceGxmSyncObject *old,SceGxmSyncObject *next,const void *d){assert(old&&next&&d);int rc=step();if(rc>=0)callback(d);return rc;}
int sceGxmDisplayQueueFinish(void){return queue_teardown_failure?-19:0;}
void sceGxmFinish(SceGxmContext *p){assert(p&&!scene);finished++;}
int sceGxmBeginScene(SceGxmContext *p,unsigned flags,const SceGxmRenderTarget *t,const SceGxmValidRegion *r,SceGxmSyncObject *v,SceGxmSyncObject *f,const SceGxmColorSurface *c,const SceGxmDepthStencilSurface *d){
 (void)f;assert(p&&!flags&&t&&!r&&!v&&c&&d&&!scene);int rc=step();if(rc>=0)scene=1;return rc;
}
int sceGxmEndScene(SceGxmContext *p,const SceGxmNotification *v,const SceGxmNotification *f){assert(p&&scene&&!v&&!f);scene=0;return step();}
int sceGxmReserveVertexDefaultUniformBuffer(SceGxmContext *p,void **out){assert(p&&scene);int rc=step();if(rc>=0)*out=uniforms;return rc;}
int sceGxmSetUniformDataF(void *out,const SceGxmProgramParameter *param,unsigned off,unsigned count,const float *v){assert(out==uniforms&&param&&!off&&count==16);/* SDL shader ABI: init_orthographic_matrix(0,w,h,0,0,1) has
 * POSITIVE Z translation. CPU paint tests never execute this uniform. */
 assert(v[10]==-2.0f&&v[14]==1.0f&&v[15]==1.0f);
 memcpy(out,v,64);return step();}
void sceGxmSetVertexProgram(SceGxmContext *p,const SceGxmVertexProgram *v){assert(p&&v&&scene);}
void sceGxmSetFragmentProgram(SceGxmContext *p,const SceGxmFragmentProgram *v){assert(p&&v&&scene);}
int sceGxmSetFragmentTexture(SceGxmContext *p,unsigned unit,const SceGxmTexture *t){assert(p&&scene&&!unit&&t);return step();}
int sceGxmSetVertexStream(SceGxmContext *p,unsigned stream,const void *v){assert(p&&scene&&!stream&&v);return step();}
int sceGxmDraw(SceGxmContext *p,SceGxmPrimitiveType type,SceGxmIndexFormat f,const void *idx,unsigned n){assert(p&&scene&&type==SCE_GXM_PRIMITIVE_TRIANGLES&&f==SCE_GXM_INDEX_FORMAT_U16&&idx&&n&&n%6==0);draws++;return step();}
void sceGxmSetViewport(SceGxmContext *p,float xo,float xs,float yo,float ys,float zo,float zs){assert(p&&scene&&xo==xs&&yo==-ys&&zo==zs);}
void sceGxmSetCullMode(SceGxmContext *p,SceGxmCullMode m){assert(p&&m==SCE_GXM_CULL_NONE);}
void sceGxmSetFrontDepthFunc(SceGxmContext *p,SceGxmDepthFunc f){assert(p&&f==SCE_GXM_DEPTH_FUNC_ALWAYS);}
void sceGxmSetFrontDepthWriteEnable(SceGxmContext *p,SceGxmDepthWriteMode m){assert(p&&m==SCE_GXM_DEPTH_WRITE_DISABLED);}
int sceGxmPadHeartbeat(const SceGxmColorSurface *c,SceGxmSyncObject *s){assert(c&&s);return step();}
static void reset(int fail){balanced();call_count=0;fail_at=fail;next_block=1;draws=finished=0;}
int main(void){
 char error[192]={0};reset(0);Ngxm *g=ngxm_open(error,sizeof(error));assert(g);int steps=call_count;
 assert(!ngxm_open(error,sizeof(error)));assert(strstr(error,"already open"));
 ngxm_close(g);balanced();
 for(int fail=1;fail<=steps;fail++){
  reset(fail);g=ngxm_open(error,sizeof(error));assert(!g);assert(error[0]);balanced();
 }
 reset(0);g=ngxm_open(error,sizeof(error));assert(g);
 uint8_t pixels[4*4*4]={0},clear[4]={1,2,3,255};uint32_t image=0,target=0;
 assert(!ngxm_texture_create(g,4,4,0,pixels,sizeof(pixels),&image));
 unsigned old_blocks=next_block;assert(ngxm_texture_create(g,4096,4096,0,NULL,0,&target)<0);assert(old_blocks==next_block);
 assert(!ngxm_texture_create(g,64,64,1,NULL,0,&target));
 /* Native screenshot must read the completed render target/frame, never the
  * next ring buffer after present. Host mock seeds bytes, not GPU raster. */
 uint8_t tiny[4]={0};int read_fences=finished;
 assert(ngxm_read_rgba(g,0,960,544,tiny,sizeof(tiny))<0);assert(read_fences==finished);
 uint8_t *shot=malloc(960u*544u*4u);assert(shot);
 assert(ngxm_read_rgba(g,0,960,544,shot,960u*544u*4u)<0);
 uint8_t *target_shot=malloc(64u*64u*4u);assert(target_shot);
 memset(find_texture(g,target)->pixels.ptr,73,64u*64u*4u);
 assert(!ngxm_read_rgba(g,target,64,64,target_shot,64u*64u*4u));assert(target_shot[0]==73);
 assert(ngxm_read_rgba(g,target,63,64,target_shot,64u*64u*4u)<0);free(target_shot);

 /* Atlas updates validate the whole request before fencing or touching pixels. */
 uint8_t patch[16]={1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16};
 Texture *updated=find_texture(g,image);assert(updated&&updated->stride==8);
 int fences=finished;
 assert(!ngxm_texture_update(g,image,1,1,2,2,patch,sizeof(patch)));
 assert(finished==fences+1);
 uint8_t *data=updated->pixels.ptr;
 assert(!memcmp(data+(1*8+1)*4,patch,8));assert(!memcmp(data+(2*8+1)*4,patch+8,8));
 assert(data[0]==0&&data[(1*8+3)*4]==0&&data[(3*8+1)*4]==0);
 uint8_t unchanged[128];memcpy(unchanged,data,sizeof(unchanged));fences=finished;
 assert(ngxm_texture_update(g,image,3,0,2,2,patch,sizeof(patch))<0);
 assert(ngxm_texture_update(g,image,0,3,2,2,patch,sizeof(patch))<0);
 assert(ngxm_texture_update(g,image,UINT32_MAX,0,2,2,patch,sizeof(patch))<0);
 assert(ngxm_texture_update(g,image,0,0,UINT32_MAX,2,patch,sizeof(patch))<0);
 assert(ngxm_texture_update(g,image,0,0,2,2,patch,sizeof(patch)-1)<0);
 assert(ngxm_texture_update(g,image,0,0,2,2,NULL,sizeof(patch))<0);
 assert(ngxm_texture_update(g,image,0,0,0,2,patch,0)<0);
 assert(ngxm_texture_update(g,0,0,0,1,1,patch,4)<0);
 assert(ngxm_texture_update(g,target,0,0,2,2,patch,sizeof(patch))<0);
 assert(ngxm_texture_update(NULL,image,0,0,2,2,patch,sizeof(patch))<0);
 assert(fences==finished&&!memcmp(unchanged,data,sizeof(unchanged)));
 NgxmVertex v[4]={{0,0,0,0,{255,255,255,255}},{10,0,1,0,{255,255,255,255}},{0,10,0,1,{255,255,255,255}},{10,10,1,1,{255,255,255,255}}};
 NgxmBatch b={image,1,0,0,1};int before=draws;
 assert(!ngxm_draw(g,target,64,64,v,4,&b,1,clear));assert(draws==before+2);assert(!scene);
 b.texture=target;before=draws;assert(ngxm_draw(g,target,64,64,v,4,&b,1,clear)<0);assert(before==draws);
 assert(!ngxm_draw(g,0,960,544,v,4,&b,1,clear));
 memset(g->display[g->back].ptr,91,960u*544u*4u);assert(!ngxm_read_rgba(g,0,960,544,shot,960u*544u*4u));assert(shot[0]==91);
 assert(!ngxm_present(g));assert(diagnostics==1);assert(!ngxm_read_rgba(g,0,960,544,shot,960u*544u*4u));assert(shot[0]==91);free(shot);assert(ngxm_present(g)<0);
 assert(!ngxm_texture_destroy(g,image));b.texture=image;before=draws;
 assert(ngxm_draw(g,0,960,544,v,4,&b,1,clear)<0);assert(before==draws);
 assert(ngxm_texture_destroy(g,image)<0);assert(ngxm_texture_destroy(g,0)<0);
 assert(ngxm_texture_update(g,image,0,0,2,2,patch,sizeof(patch))<0);
 uint32_t video_target=0;assert(!ngxm_texture_create(g,960,544,1,NULL,0,&video_target));
 void *yuv=aligned_alloc(64,960u*544u*3u/2u);assert(yuv);memset(yuv,128,960u*544u*3u/2u);
 before=draws;int video_fences=finished;int video_begin=call_count;
 assert(!ngxm_video_capture(g,video_target,yuv,960,544,960u*544u*3u/2u));
 assert(draws==before+2&&finished>=video_fences+2&&!scene);
 int video_steps=call_count-video_begin;
 NgxmVertex *video_vertices=(NgxmVertex*)g->stream.ptr+4;
 assert(fabsf(video_vertices[2].v-540.0f/544.0f)<0.00001f&&video_vertices[3].y==544);
 for(int fail=1;fail<=video_steps;fail++){
  unsigned live=0;for(unsigned i=0;i<NGXM_MAX_TEXTURES;i++)live+=g->textures[i].live!=0;
  uint32_t budget=g->texture_bytes;fail_at=call_count+fail;
  assert(ngxm_video_capture(g,video_target,yuv,960,544,960u*544u*3u/2u)<0);fail_at=0;assert(!scene&&g->texture_bytes==budget);
  unsigned after=0;for(unsigned i=0;i<NGXM_MAX_TEXTURES;i++)after+=g->textures[i].live!=0;assert(after==live);
 }
 assert(!ngxm_video_capture(g,video_target,yuv,960,540,960u*540u*3u/2u));
 before=draws;
 assert(ngxm_video_capture(g,video_target,(char*)yuv+1,960,544,960u*544u*3u/2u)<0);
 assert(ngxm_video_capture(g,video_target,yuv,959,544,960u*544u*3u/2u)<0);
 assert(ngxm_video_capture(g,video_target,yuv,960,543,960u*544u*3u/2u)<0);
 assert(ngxm_video_capture(g,video_target,yuv,960,544,1)<0);
 assert(ngxm_video_capture(g,target,yuv,960,544,960u*544u*3u/2u)<0);
 assert(draws==before);
 for(int cycle=0;cycle<100;cycle++){uint32_t budget=g->texture_bytes;assert(!ngxm_video_capture(g,video_target,yuv,960,544,960u*544u*3u/2u));assert(g->texture_bytes==budget&&!scene);}
 printf("Native video100captures: two draw batches/capture, >=two finish barriers/capture, no retained decoder descriptor/texture budget drift; failurepoints=%d (host mock, not FPS)\n",video_steps);
 free(yuv);assert(!ngxm_texture_destroy(g,video_target));
 assert(ngxm_buttons()==0x4000);
 assert(!ngxm_texture_destroy(g,target));ngxm_close(g);balanced();
 /* IDs from an old device must not name resources allocated by a later one. */
 reset(0);g=ngxm_open(error,sizeof(error));assert(g);uint32_t newer=0;
 assert(!ngxm_texture_create(g,4,4,0,pixels,sizeof(pixels),&newer));assert(newer>target);
 assert(ngxm_texture_destroy(g,image)<0);
 ngxm_close(g);balanced();
 /* Every failed texture/target allocation must release its partial resources. */
 reset(0);g=ngxm_open(error,sizeof(error));assert(g);
 int baseline=call_count;assert(!ngxm_texture_create(g,64,64,1,NULL,0,&target));int texture_steps=call_count-baseline;
 assert(!ngxm_texture_destroy(g,target));ngxm_close(g);balanced();
 for(int fail=1;fail<=texture_steps;fail++){
  reset(0);g=ngxm_open(error,sizeof(error));assert(g);uint32_t id=0xdeadbeef;
  uint32_t budget=g->texture_bytes;int old_objects=objects;
  fail_at=call_count+fail;
  assert(ngxm_texture_create(g,64,64,1,NULL,0,&id)<0);
  assert(id==0xdeadbeef&&g->texture_bytes==budget&&objects==old_objects);
  fail_at=0;ngxm_close(g);balanced();
 }
 /* Each fallible command call must still close its scene. */
 for(int fail=1;fail<=12;fail++){
  reset(0);g=ngxm_open(error,sizeof(error));assert(g);b.texture=0;
  fail_at=call_count+fail;(void)ngxm_draw(g,0,960,544,v,4,&b,1,clear);assert(!scene);
  fail_at=0;ngxm_close(g);balanced();
 }
 /* Teardown cannot free display-owned memory on an API failure. */
 reset(0);g=ngxm_open(error,sizeof(error));assert(g);queue_teardown_failure=1;
 ngxm_close(g);assert(atomic_load(&active_device)&&objects>0);assert(!ngxm_open(error,sizeof(error)));
 queue_teardown_failure=0;ngxm_close(g);balanced();
 reset(0);g=ngxm_open(error,sizeof(error));assert(g);b.texture=0;
 assert(!ngxm_draw(g,0,960,544,v,4,&b,1,clear));assert(!ngxm_present(g));
 display_detach_failure=1;ngxm_close(g);assert(atomic_load(&active_device)&&objects>0);
 display_detach_failure=0;ngxm_close(g);balanced();
 printf("Native GXM init/texture failure sweeps: %d/%d checked failure points; ownership/feedback/cleanup: PASS (mock)\n",steps,texture_steps);
 return 0;
}
