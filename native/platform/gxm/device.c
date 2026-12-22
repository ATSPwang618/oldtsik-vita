/* Direct VitaSDK GXM device. No SDL, vitaGL or vita2d calls or headers.
 * GPU ownership first: this baseline finishes outstanding work before reusing
 * the CPU stream, sampling a rendered target, or freeing texture memory. */
#include "device.h"
#include "contract.h"
#include "texture_v.h"
#include "texture_f.h"
#include <psp2/gxm.h>
#include <psp2/display.h>
#include <psp2/ctrl.h>
#include <psp2/kernel/sysmem.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <limits.h>

#define WIDTH 960u
#define HEIGHT 544u
#define BUFFERS 3u
#define SHADER_BYTES (64u*1024u)
#define ALIGN_UP(n,a) (((n)+(a)-1u)&~((a)-1u))
#define CHECK(g,call) do { int result_=(call); if(result_<0)return failure((g),#call,result_); } while(0)

typedef struct {SceUID uid;void *ptr;uint32_t bytes,offset;int mapping,mapped;} Memory;
typedef struct {
    uint32_t id,width,height,stride;int live,is_target;
    Memory pixels,depth_memory;
    SceGxmTexture descriptor;
    SceGxmColorSurface color;
    SceGxmDepthStencilSurface depth;
    SceGxmRenderTarget *target;
} Texture;
typedef struct {void *address;atomic_int *error;} DisplayData;
struct Ngxm {
    int initialized,owns_device,displayed,screen_ready;
    atomic_int display_error;
    char error[192];
    SceGxmContext *context;
    void *host_memory;
    Memory vdm,vertex_ring,fragment_ring,fragment_usse;
    Memory patcher_memory,patcher_vusse,patcher_fusse,stream,indices;
    Memory display[BUFFERS],depth_memory;
    SceGxmColorSurface color[BUFFERS];
    SceGxmDepthStencilSurface depth;
    SceGxmSyncObject *sync[BUFFERS];
    SceGxmRenderTarget *screen_target;
    SceGxmShaderPatcher *patcher;
    SceGxmShaderPatcherId vertex_id,fragment_id;
    int registered_vertex,registered_fragment;
    SceGxmVertexProgram *vertex_program;
    SceGxmFragmentProgram *fragment_program[3];
    const SceGxmProgramParameter *matrix;
    Texture textures[NGXM_MAX_TEXTURES];
    uint32_t front,back,texture_bytes,presents;
};
/* Rust enqueues this bounded diagnostic; never block the render thread on
 * the VitaDeck/console transport. The string is consumed synchronously. */
void bg_native_gxm_log(const char *line);
static atomic_int active_device;
/* Never recycle handles across device lifetimes. UINT32_MAX is exhaustion. */
static uint32_t next_texture_id=1;

static int failure(Ngxm *g,const char *stage,int code){
    snprintf(g->error,sizeof(g->error),"%.170s: %08x",stage,(unsigned)code);return -1;
}
const char *ngxm_error(Ngxm *g){return g?g->error:"No native GXM device";}
static void memory_free(Memory *m){
    if(!m->bytes)return;
    if(m->mapped){
        if(m->mapping==1)sceGxmUnmapVertexUsseMemory(m->ptr);
        else if(m->mapping==2)sceGxmUnmapFragmentUsseMemory(m->ptr);
        else sceGxmUnmapMemory(m->ptr);
    }
    sceKernelFreeMemBlock(m->uid);memset(m,0,sizeof(*m));
}
static int memory_alloc(Ngxm *g,Memory *m,uint32_t bytes,int cdram,int mapping){
    if(!bytes||m->bytes)return failure(g,"invalid memory request",-1);
    uint32_t alignment=cdram?256u*1024u:4096u;
    if(bytes>UINT32_MAX-alignment)return failure(g,"memory request overflow",-1);
    m->bytes=ALIGN_UP(bytes,alignment);m->mapping=mapping;
    m->uid=sceKernelAllocMemBlock("Tsukihime native GXM",cdram?SCE_KERNEL_MEMBLOCK_TYPE_USER_CDRAM_RW:SCE_KERNEL_MEMBLOCK_TYPE_USER_RW_UNCACHE,m->bytes,NULL);
    if(m->uid<0){int rc=m->uid;memset(m,0,sizeof(*m));return failure(g,"sceKernelAllocMemBlock",rc);}
    int rc=sceKernelGetMemBlockBase(m->uid,&m->ptr);
    if(rc>=0){
        if(mapping==1)rc=sceGxmMapVertexUsseMemory(m->ptr,m->bytes,&m->offset);
        else if(mapping==2)rc=sceGxmMapFragmentUsseMemory(m->ptr,m->bytes,&m->offset);
        else rc=sceGxmMapMemory(m->ptr,m->bytes,SCE_GXM_MEMORY_ATTRIB_READ|SCE_GXM_MEMORY_ATTRIB_WRITE);
    }
    if(rc<0){memory_free(m);return failure(g,"map GPU memory",rc);}
    m->mapped=1;memset(m->ptr,0,m->bytes);return 0;
}
static void display_callback(const void *arg){
    const DisplayData *d=arg;
    SceDisplayFrameBuf fb={0};fb.size=sizeof(fb);fb.base=d->address;
    fb.pitch=WIDTH;fb.pixelformat=SCE_DISPLAY_PIXELFORMAT_A8B8G8R8;fb.width=WIDTH;fb.height=HEIGHT;
    int rc=sceDisplaySetFrameBuf(&fb,SCE_DISPLAY_SETBUF_NEXTFRAME);
    if(rc>=0)rc=sceDisplayWaitVblankStart();
    if(rc<0)atomic_store(d->error,rc);
}
static int make_target(Ngxm *g,uint32_t width,uint32_t height,SceGxmRenderTarget **out){
    SceGxmRenderTargetParams p={0};p.width=width;p.height=height;p.scenesPerFrame=1;
    p.multisampleMode=SCE_GXM_MULTISAMPLE_NONE;p.driverMemBlock=-1;
    CHECK(g,sceGxmCreateRenderTarget(&p,out));return 0;
}
static int make_depth(Ngxm *g,uint32_t width,uint32_t height,Memory *memory,SceGxmDepthStencilSurface *out){
    uint32_t stride=ALIGN_UP(width,SCE_GXM_TILE_SIZEX),rows=ALIGN_UP(height,SCE_GXM_TILE_SIZEY);
    if(memory_alloc(g,memory,stride*rows*4u,0,0)<0)return -1;
    CHECK(g,sceGxmDepthStencilSurfaceInit(out,SCE_GXM_DEPTH_STENCIL_FORMAT_S8D24,SCE_GXM_DEPTH_STENCIL_SURFACE_TILED,stride,memory->ptr,NULL));return 0;
}
static void *patcher_alloc(void *user,unsigned bytes){(void)user;return malloc(bytes);}
static void patcher_free(void *user,void *p){(void)user;free(p);}
static int make_programs(Ngxm *g){
    if(memory_alloc(g,&g->patcher_memory,SHADER_BYTES,0,0)<0||
       memory_alloc(g,&g->patcher_vusse,SHADER_BYTES,0,1)<0||
       memory_alloc(g,&g->patcher_fusse,SHADER_BYTES,0,2)<0)return -1;
    SceGxmShaderPatcherParams p={0};
    p.hostAllocCallback=patcher_alloc;p.hostFreeCallback=patcher_free;
    p.bufferMem=g->patcher_memory.ptr;p.bufferMemSize=g->patcher_memory.bytes;
    p.vertexUsseMem=g->patcher_vusse.ptr;p.vertexUsseMemSize=g->patcher_vusse.bytes;p.vertexUsseOffset=g->patcher_vusse.offset;
    p.fragmentUsseMem=g->patcher_fusse.ptr;p.fragmentUsseMemSize=g->patcher_fusse.bytes;p.fragmentUsseOffset=g->patcher_fusse.offset;
    CHECK(g,sceGxmShaderPatcherCreate(&p,&g->patcher));
    const SceGxmProgram *vp=(const SceGxmProgram *)ngxm_texture_v,*fp=(const SceGxmProgram *)ngxm_texture_f;
    CHECK(g,sceGxmProgramCheck(vp));CHECK(g,sceGxmProgramCheck(fp));
    CHECK(g,sceGxmShaderPatcherRegisterProgram(g->patcher,vp,&g->vertex_id));g->registered_vertex=1;
    CHECK(g,sceGxmShaderPatcherRegisterProgram(g->patcher,fp,&g->fragment_id));g->registered_fragment=1;
    const SceGxmProgramParameter *position=sceGxmProgramFindParameterByName(vp,"aPosition");
    const SceGxmProgramParameter *uv=sceGxmProgramFindParameterByName(vp,"aTexcoord");
    const SceGxmProgramParameter *color=sceGxmProgramFindParameterByName(vp,"aColor");
    g->matrix=sceGxmProgramFindParameterByName(vp,"wvp");
    if(!position||!uv||!color||!g->matrix)return failure(g,"shader parameter contract",-1);
    SceGxmVertexAttribute a[3]={{0}};
    a[0].streamIndex=0;a[0].offset=0;a[0].format=SCE_GXM_ATTRIBUTE_FORMAT_F32;a[0].componentCount=2;a[0].regIndex=sceGxmProgramParameterGetResourceIndex(position);
    a[1].streamIndex=0;a[1].offset=8;a[1].format=SCE_GXM_ATTRIBUTE_FORMAT_F32;a[1].componentCount=2;a[1].regIndex=sceGxmProgramParameterGetResourceIndex(uv);
    a[2].streamIndex=0;a[2].offset=16;a[2].format=SCE_GXM_ATTRIBUTE_FORMAT_U8N;a[2].componentCount=4;a[2].regIndex=sceGxmProgramParameterGetResourceIndex(color);
    SceGxmVertexStream stream={0};stream.stride=sizeof(NgxmVertex);stream.indexSource=SCE_GXM_INDEX_SOURCE_INDEX_16BIT;
    CHECK(g,sceGxmShaderPatcherCreateVertexProgram(g->patcher,g->vertex_id,a,3,&stream,1,&g->vertex_program));
    for(unsigned i=0;i<3;i++){
        SceGxmBlendInfo blend={0};blend.colorMask=SCE_GXM_COLOR_MASK_ALL;
        if(i){
            blend.colorFunc=blend.alphaFunc=SCE_GXM_BLEND_FUNC_ADD;
            blend.colorSrc=SCE_GXM_BLEND_FACTOR_SRC_ALPHA;
            blend.colorDst=i==2?SCE_GXM_BLEND_FACTOR_ONE:SCE_GXM_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA;
            blend.alphaSrc=i==2?SCE_GXM_BLEND_FACTOR_ZERO:SCE_GXM_BLEND_FACTOR_ONE;
            blend.alphaDst=i==2?SCE_GXM_BLEND_FACTOR_ONE:SCE_GXM_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA;
        }
        CHECK(g,sceGxmShaderPatcherCreateFragmentProgram(g->patcher,g->fragment_id,SCE_GXM_OUTPUT_REGISTER_FORMAT_UCHAR4,SCE_GXM_MULTISAMPLE_NONE,&blend,vp,&g->fragment_program[i]));
    }
    return 0;
}
static Texture *find_texture(Ngxm *g,uint32_t id){
    for(unsigned i=0;i<NGXM_MAX_TEXTURES;i++)if(g->textures[i].live&&g->textures[i].id==id)return &g->textures[i];
    return NULL;
}
static void discard_texture(Ngxm *g,Texture *t){
    if(t->target)sceGxmDestroyRenderTarget(t->target);
    g->texture_bytes-=t->pixels.bytes+t->depth_memory.bytes;
    memory_free(&t->depth_memory);memory_free(&t->pixels);memset(t,0,sizeof(*t));
}
static int create_texture(Ngxm *g,Texture *t,uint32_t id,uint32_t width,uint32_t height,int target,const uint8_t *rgba,size_t bytes){
    if(!width||!height||width>NGXM_MAX_DIMENSION||height>NGXM_MAX_DIMENSION||target<0||target>1||(!rgba&&bytes)||(rgba&&bytes!=(size_t)width*height*4u))return failure(g,"invalid RGBA texture dimensions/data",-1);
    uint32_t stride=ALIGN_UP(width,8u),pixel_bytes=stride*height*4u;
    int cdram=pixel_bytes>=256u*1024u;
    uint32_t allocation=ALIGN_UP(pixel_bytes,cdram?256u*1024u:4096u);
    uint32_t depth_bytes=target?ALIGN_UP(ALIGN_UP(width,SCE_GXM_TILE_SIZEX)*ALIGN_UP(height,SCE_GXM_TILE_SIZEY)*4u,4096u):0;
    if(allocation>NGXM_TEXTURE_BUDGET-g->texture_bytes||depth_bytes>NGXM_TEXTURE_BUDGET-g->texture_bytes-allocation)return failure(g,"native texture budget exceeded",-1);
    t->id=id;t->width=width;t->height=height;t->stride=stride;t->is_target=target;
    if(memory_alloc(g,&t->pixels,pixel_bytes,cdram,0)<0)return -1;
    g->texture_bytes+=t->pixels.bytes;
    if(rgba)for(uint32_t row=0;row<height;row++)memcpy((uint8_t *)t->pixels.ptr+(size_t)row*stride*4u,rgba+(size_t)row*width*4u,width*4u);
    int rc=sceGxmTextureInitLinear(&t->descriptor,t->pixels.ptr,SCE_GXM_TEXTURE_FORMAT_U8U8U8U8_ABGR,width,height,0);
    if(rc<0){failure(g,"initialize RGBA texture",rc);discard_texture(g,t);return -1;}
    rc=sceGxmTextureSetUAddrMode(&t->descriptor,SCE_GXM_TEXTURE_ADDR_CLAMP);
    if(rc>=0)rc=sceGxmTextureSetVAddrMode(&t->descriptor,SCE_GXM_TEXTURE_ADDR_CLAMP);
    if(rc<0){failure(g,"texture address mode",rc);discard_texture(g,t);return -1;}
    if(target){
        rc=sceGxmColorSurfaceInit(&t->color,SCE_GXM_COLOR_FORMAT_A8B8G8R8,SCE_GXM_COLOR_SURFACE_LINEAR,SCE_GXM_COLOR_SURFACE_SCALE_NONE,SCE_GXM_OUTPUT_REGISTER_SIZE_32BIT,width,height,stride,t->pixels.ptr);
        if(rc<0){failure(g,"initialize target color surface",rc);discard_texture(g,t);return -1;}
        rc=make_depth(g,width,height,&t->depth_memory,&t->depth);
        g->texture_bytes+=t->depth_memory.bytes;
        if(rc<0||make_target(g,width,height,&t->target)<0){discard_texture(g,t);return -1;}
    }
    t->live=1;return 0;
}
int ngxm_texture_create(Ngxm *g,uint32_t width,uint32_t height,int target,const uint8_t *rgba,size_t bytes,uint32_t *id){
    if(!g||!id)return -1;
    if(next_texture_id==UINT32_MAX)return failure(g,"texture handle space exhausted",-1);
    for(unsigned i=1;i<NGXM_MAX_TEXTURES;i++)if(!g->textures[i].live){
        if(create_texture(g,&g->textures[i],next_texture_id,width,height,target,rgba,bytes)<0)return -1;
        *id=next_texture_id++;return 0;
    }
    return failure(g,"texture slot capacity exceeded",-1);
}
/* Caller supplies tightly packed RGBA rows, never render-target/white pixels.
 * Validate before the fence: a rejected request has no GPU or memory effects. */
int ngxm_texture_update(Ngxm *g,uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,const uint8_t *rgba,size_t bytes){
    if(!g)return -1;
    Texture *t=find_texture(g,id);
    if(!id||!t||t->is_target||!rgba||!width||!height||
       x>=t->width||y>=t->height||width>t->width-x||height>t->height-y||
       bytes!=(size_t)width*height*4u)return failure(g,"invalid RGBA texture update",-1);
    sceGxmFinish(g->context);
    for(uint32_t row=0;row<height;row++)
        memcpy((uint8_t *)t->pixels.ptr+((size_t)(y+row)*t->stride+x)*4u,rgba+(size_t)row*width*4u,(size_t)width*4u);
    return 0;
}
int ngxm_texture_destroy(Ngxm *g,uint32_t id){
    if(!g)return -1;
    Texture *t=find_texture(g,id);
    if(!id||!t)return failure(g,"invalid or stale texture handle",-1);
    sceGxmFinish(g->context);discard_texture(g,t);return 0;
}
static int initialize(Ngxm *g){
    SceGxmInitializeParams p={0};p.displayQueueMaxPendingCount=2;
    p.displayQueueCallback=display_callback;p.displayQueueCallbackDataSize=sizeof(DisplayData);
    p.parameterBufferSize=SCE_GXM_DEFAULT_PARAMETER_BUFFER_SIZE;
    CHECK(g,sceGxmInitialize(&p));g->initialized=1;
    if(memory_alloc(g,&g->vdm,SCE_GXM_DEFAULT_VDM_RING_BUFFER_SIZE,0,0)<0||
       memory_alloc(g,&g->vertex_ring,SCE_GXM_DEFAULT_VERTEX_RING_BUFFER_SIZE,0,0)<0||
       memory_alloc(g,&g->fragment_ring,SCE_GXM_DEFAULT_FRAGMENT_RING_BUFFER_SIZE,0,0)<0||
       memory_alloc(g,&g->fragment_usse,SCE_GXM_DEFAULT_FRAGMENT_USSE_RING_BUFFER_SIZE,0,2)<0)return -1;
    g->host_memory=calloc(1,SCE_GXM_MINIMUM_CONTEXT_HOST_MEM_SIZE);
    if(!g->host_memory)return failure(g,"context host allocation",-1);
    SceGxmContextParams context={0};context.hostMem=g->host_memory;context.hostMemSize=SCE_GXM_MINIMUM_CONTEXT_HOST_MEM_SIZE;
    context.vdmRingBufferMem=g->vdm.ptr;context.vdmRingBufferMemSize=g->vdm.bytes;
    context.vertexRingBufferMem=g->vertex_ring.ptr;context.vertexRingBufferMemSize=g->vertex_ring.bytes;
    context.fragmentRingBufferMem=g->fragment_ring.ptr;context.fragmentRingBufferMemSize=g->fragment_ring.bytes;
    context.fragmentUsseRingBufferMem=g->fragment_usse.ptr;context.fragmentUsseRingBufferMemSize=g->fragment_usse.bytes;context.fragmentUsseRingBufferOffset=g->fragment_usse.offset;
    CHECK(g,sceGxmCreateContext(&context,&g->context));
    if(make_target(g,WIDTH,HEIGHT,&g->screen_target)<0||make_depth(g,WIDTH,HEIGHT,&g->depth_memory,&g->depth)<0||make_programs(g)<0)return -1;
    for(unsigned i=0;i<BUFFERS;i++){
        if(memory_alloc(g,&g->display[i],WIDTH*HEIGHT*4u,1,0)<0)return -1;
        CHECK(g,sceGxmColorSurfaceInit(&g->color[i],SCE_GXM_COLOR_FORMAT_A8B8G8R8,SCE_GXM_COLOR_SURFACE_LINEAR,SCE_GXM_COLOR_SURFACE_SCALE_NONE,SCE_GXM_OUTPUT_REGISTER_SIZE_32BIT,WIDTH,HEIGHT,WIDTH,g->display[i].ptr));
        CHECK(g,sceGxmSyncObjectCreate(&g->sync[i]));
    }
    if(memory_alloc(g,&g->stream,(NGXM_MAX_QUADS*4u+4u)*sizeof(NgxmVertex),0,0)<0||
       memory_alloc(g,&g->indices,NGXM_MAX_QUADS*6u*sizeof(uint16_t),0,0)<0)return -1;
    uint16_t *indices=g->indices.ptr;
    for(unsigned q=0;q<NGXM_MAX_QUADS;q++){
        const uint16_t quad[]={q*4u,q*4u+1u,q*4u+2u,q*4u+2u,q*4u+1u,q*4u+3u};
        memcpy(indices+q*6u,quad,sizeof(quad));
    }
    const uint8_t white[]={255,255,255,255};
    if(create_texture(g,&g->textures[0],0,1,1,0,white,sizeof(white))<0)return -1;
    g->front=0;g->back=1;
    CHECK(g,sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG));return 0;
}
Ngxm *ngxm_open(char *error,size_t capacity){
    int expected=0;
    if(!atomic_compare_exchange_strong(&active_device,&expected,1)){
        if(error&&capacity)snprintf(error,capacity,"native GXM device already open");return NULL;
    }
    Ngxm *g=calloc(1,sizeof(*g));
    if(!g){atomic_store(&active_device,0);if(error&&capacity)snprintf(error,capacity,"allocate native GXM state");return NULL;}
    g->owns_device=1;atomic_init(&g->display_error,0);
    if(initialize(g)<0){if(error&&capacity)snprintf(error,capacity,"%s",g->error);ngxm_close(g);return NULL;}
    return g;
}
void ngxm_close(Ngxm *g){
    if(!g)return;
    if(g->context)sceGxmFinish(g->context);
    /* On an unexpected teardown failure, quarantine this one bounded device
     * rather than free memory that scanout/callbacks might still reference.
     * active_device remains set; no second device can compound the retention. */
    if(g->initialized&&sceGxmDisplayQueueFinish()<0){failure(g,"display queue teardown; memory retained",-1);return;}
    if(g->displayed){
        if(sceDisplaySetFrameBuf(NULL,SCE_DISPLAY_SETBUF_NEXTFRAME)<0||sceDisplayWaitVblankStart()<0){failure(g,"detach display; memory retained",-1);return;}
    }
    for(unsigned i=0;i<NGXM_MAX_TEXTURES;i++)if(g->textures[i].live||g->textures[i].pixels.bytes||g->textures[i].depth_memory.bytes)discard_texture(g,&g->textures[i]);
    for(unsigned i=0;i<3;i++)if(g->fragment_program[i])sceGxmShaderPatcherReleaseFragmentProgram(g->patcher,g->fragment_program[i]);
    if(g->vertex_program)sceGxmShaderPatcherReleaseVertexProgram(g->patcher,g->vertex_program);
    if(g->registered_vertex)sceGxmShaderPatcherUnregisterProgram(g->patcher,g->vertex_id);
    if(g->registered_fragment)sceGxmShaderPatcherUnregisterProgram(g->patcher,g->fragment_id);
    if(g->patcher)sceGxmShaderPatcherDestroy(g->patcher);
    if(g->screen_target)sceGxmDestroyRenderTarget(g->screen_target);
    if(g->context)sceGxmDestroyContext(g->context);
    for(unsigned i=0;i<BUFFERS;i++){
        if(g->sync[i])sceGxmSyncObjectDestroy(g->sync[i]);memory_free(&g->display[i]);
    }
    memory_free(&g->depth_memory);memory_free(&g->stream);memory_free(&g->indices);
    memory_free(&g->patcher_fusse);memory_free(&g->patcher_vusse);memory_free(&g->patcher_memory);
    memory_free(&g->fragment_usse);memory_free(&g->fragment_ring);memory_free(&g->vertex_ring);memory_free(&g->vdm);
    free(g->host_memory);
    if(g->initialized)sceGxmTerminate();
    if(g->owns_device)atomic_store(&active_device,0);
    free(g);
}
static int draw_batch(Ngxm *g,Texture *t,uint32_t blend,uint32_t filter,const NgxmVertex *vertices,uint32_t quads){
    SceGxmTexture descriptor=t->descriptor;
    SceGxmTextureFilter f=filter?SCE_GXM_TEXTURE_FILTER_LINEAR:SCE_GXM_TEXTURE_FILTER_POINT;
    CHECK(g,sceGxmTextureSetMinFilter(&descriptor,f));CHECK(g,sceGxmTextureSetMagFilter(&descriptor,f));
    sceGxmSetFragmentProgram(g->context,g->fragment_program[blend]);
    CHECK(g,sceGxmSetFragmentTexture(g->context,0,&descriptor));
    CHECK(g,sceGxmSetVertexStream(g->context,0,vertices));
    CHECK(g,sceGxmDraw(g->context,SCE_GXM_PRIMITIVE_TRIANGLES,SCE_GXM_INDEX_FORMAT_U16,g->indices.ptr,quads*6u));return 0;
}
int ngxm_draw(Ngxm *g,uint32_t target,uint32_t width,uint32_t height,const NgxmVertex *vertices,size_t nv,const NgxmBatch *batches,size_t nb,const uint8_t clear[4]){
    if(!g)return -1;
    if(!clear||ngxm_validate(width,height,vertices,nv,batches,nb)<0)return failure(g,"invalid command buffer",-1);
    Texture *out=target?find_texture(g,target):NULL;
    if((target&&(!out||!out->is_target||width!=out->width||height!=out->height))||(!target&&(width!=WIDTH||height!=HEIGHT)))return failure(g,"invalid output target",-1);
    for(size_t i=0;i<nb;i++){
        Texture *t=find_texture(g,batches[i].texture);
        if(!t||(target&&t==out))return failure(g,"stale texture or target feedback loop",-1);
    }
    int display_error=atomic_load(&g->display_error);
    if(display_error<0)return failure(g,"display queue callback",display_error);
    /* One correctness barrier per submission, never one finish per glyph. */
    sceGxmFinish(g->context);
    NgxmVertex *stream=g->stream.ptr;
    NgxmVertex background[4]={{0,0,0,0,{0}},{(float)width,0,1,0,{0}},{0,(float)height,0,1,{0}},{(float)width,(float)height,1,1,{0}}};
    for(unsigned i=0;i<4;i++)memcpy(background[i].color,clear,4);
    memcpy(stream,background,sizeof(background));if(nv)memcpy(stream+4,vertices,nv*sizeof(*vertices));
    CHECK(g,sceGxmBeginScene(g->context,0,out?out->target:g->screen_target,NULL,NULL,out?NULL:g->sync[g->back],out?&out->color:&g->color[g->back],out?&out->depth:&g->depth));
    sceGxmSetViewport(g->context,width*0.5f,width*0.5f,height*0.5f,-(float)height*0.5f,0.5f,0.5f);
    sceGxmSetCullMode(g->context,SCE_GXM_CULL_NONE);
    sceGxmSetFrontDepthFunc(g->context,SCE_GXM_DEPTH_FUNC_ALWAYS);
    sceGxmSetFrontDepthWriteEnable(g->context,SCE_GXM_DEPTH_WRITE_DISABLED);
    sceGxmSetVertexProgram(g->context,g->vertex_program);
    /* Match the bundled SDL GXP orthographic ABI (near=0, far=1):
     * its Z translation is POSITIVE. A CPU paint oracle cannot test this. */
    float matrix[16]={0};matrix[0]=2.0f/width;matrix[5]=-2.0f/height;matrix[10]=-2.0f;matrix[12]=-1.0f;matrix[13]=1.0f;matrix[14]=1.0f;matrix[15]=1.0f;
    void *uniform=NULL;int rc=sceGxmReserveVertexDefaultUniformBuffer(g->context,&uniform);
    if(rc>=0)rc=sceGxmSetUniformDataF(uniform,g->matrix,0,16,matrix);
    if(rc>=0)rc=draw_batch(g,&g->textures[0],0,0,stream,1);
    for(size_t i=0;rc>=0&&i<nb;i++){
        const NgxmBatch *b=&batches[i];
        rc=draw_batch(g,find_texture(g,b->texture),b->blend,b->filter,stream+4u+(size_t)b->first_quad*4u,b->quads);
    }
    int end=sceGxmEndScene(g->context,NULL,NULL);
    if(rc<0)return failure(g,"submit native batch",rc);
    if(end<0)return failure(g,"end native scene",end);
    if(!target)g->screen_ready=1;
    return 0;
}
/* Deliberate screenshot/save operation only; never per-frame UI readback. */
int ngxm_read_rgba(Ngxm *g,uint32_t target,uint32_t width,uint32_t height,uint8_t *rgba,size_t bytes){
    if(!g)return -1;
    Texture *t=target?find_texture(g,target):NULL;
    if(!rgba||!width||!height||width>NGXM_MAX_DIMENSION||height>NGXM_MAX_DIMENSION||bytes!=(size_t)width*height*4u||
       (target&&(!t||!t->is_target||t->width!=width||t->height!=height))||
       (!target&&(width!=WIDTH||height!=HEIGHT||(!g->screen_ready&&!g->displayed))))return failure(g,"invalid screenshot source/bytes",-1);
    sceGxmFinish(g->context);
    uint32_t stride=t?t->stride:WIDTH;
    const uint8_t *source=t?t->pixels.ptr:g->display[g->screen_ready?g->back:g->front].ptr;
    for(uint32_t y=0;y<height;y++)memcpy(rgba+(size_t)y*width*4u,source+(size_t)y*stride*4u,(size_t)width*4u);
    return 0;
}
/* Three sparse, read-only observations, not per-frame screenshots or a claim
 * that the panel is working. GPU completion must precede CPU sampling. */
static void present_diagnostic(Ngxm *g){
    if(g->presents!=1&&g->presents!=60&&g->presents!=600)return;
    sceGxmFinish(g->context);
    const uint8_t *rgba=g->display[g->back].ptr;
    unsigned nonblack=0,peak=0;
    for(unsigned y=0;y<4;y++)for(unsigned x=0;x<8;x++){
        size_t offset=((size_t)(y*(HEIGHT-1u)/3u)*WIDTH+x*(WIDTH-1u)/7u)*4u;
        unsigned max=rgba[offset];if(rgba[offset+1]>max)max=rgba[offset+1];if(rgba[offset+2]>max)max=rgba[offset+2];
        nonblack+=max!=0;if(max>peak)peak=max;
    }
    char line[224];
    snprintf(line,sizeof(line),"GXM present=%u framebuffer_grid=32 nonblack=%u peak_rgb=%u projection_z=+1 (GPU buffer, not panel proof)\n",g->presents,nonblack,peak);
    bg_native_gxm_log(line);
}
int ngxm_present(Ngxm *g){
    if(!g)return -1;
    if(!g->screen_ready)return failure(g,"present requires completed screen scene",-1);
    g->presents++;present_diagnostic(g);
    CHECK(g,sceGxmPadHeartbeat(&g->color[g->back],g->sync[g->back]));
    DisplayData d={g->display[g->back].ptr,&g->display_error};
    CHECK(g,sceGxmDisplayQueueAddEntry(g->sync[g->front],g->sync[g->back],&d));
    g->front=g->back;g->back=(g->back+1u)%BUFFERS;g->screen_ready=0;g->displayed=1;return 0;
}
uint32_t ngxm_buttons(void){SceCtrlData pad={0};return sceCtrlPeekBufferPositive(0,&pad,1)>0?pad.buttons:0;}

/* Decoder memory is borrowed only for this call. The owner guarantees a mapped
 * allocation span and does not poll/recycle the next decoder frame until return.
 * Always fence sampling before removing the temporary descriptor, even on error.
 * No plane upload/conversion/readback or ownership transfer occurs on CPU. */
int ngxm_video_capture(Ngxm *g,uint32_t target,const void *frame,uint32_t width,uint32_t height,size_t bytes){
 if(!g)return -1;
 Texture *out=find_texture(g,target);
 if(!out||!out->is_target||out->width!=960||out->height!=544||!frame||((uintptr_t)frame&63u)||width!=960||
    (height!=540&&height!=544)||bytes!=(size_t)width*height*3u/2u)return failure(g,"invalid mapped video frame/target",-1);
 Texture *borrowed=NULL;
 for(unsigned i=1;i<NGXM_MAX_TEXTURES;i++)if(!g->textures[i].live){borrowed=&g->textures[i];break;}
 if(!borrowed||next_texture_id==UINT32_MAX)return failure(g,"video descriptor capacity",-1);
 SceGxmTexture descriptor;
 int rc=sceGxmTextureInitLinear(&descriptor,frame,SCE_GXM_TEXTURE_FORMAT_YVU420P2_CSC1,width,height,0);
 if(rc>=0)rc=sceGxmTextureValidate(&descriptor);
 if(rc>=0)rc=sceGxmSetYuvProfile(g->context,1,SCE_GXM_YUV_PROFILE_BT709_STANDARD);
 if(rc<0)return failure(g,"video YUV descriptor/profile",rc);
 *borrowed=(Texture){.id=next_texture_id++,.width=width,.height=height,.stride=width,.live=1,.descriptor=descriptor};
 float bottom=540.0f/(float)height;
 NgxmVertex vertices[4]={{0,0,0,0,{255,255,255,255}},{960,0,1,0,{255,255,255,255}},
  {0,544,0,bottom,{255,255,255,255}},{960,544,1,bottom,{255,255,255,255}}};
 NgxmBatch batch={borrowed->id,0,1,0,1};uint8_t clear[4]={0,0,0,255};
 rc=ngxm_draw(g,target,960,544,vertices,4,&batch,1,clear);
 sceGxmFinish(g->context);memset(borrowed,0,sizeof(*borrowed));return rc;
}
