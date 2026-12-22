#ifndef BG_NATIVE_GXM_DEVICE_H
#define BG_NATIVE_GXM_DEVICE_H
#include <stddef.h>
#include <stdint.h>
#define NGXM_MAX_QUADS 8192u
#define NGXM_MAX_DIMENSION 4096u
#define NGXM_MAX_TEXTURES 64u
#define NGXM_TEXTURE_BUDGET (32u*1024u*1024u)
typedef struct {float x,y,u,v;uint8_t color[4];} NgxmVertex;
typedef struct {uint32_t texture,blend,filter,first_quad,quads;} NgxmBatch;
_Static_assert(sizeof(NgxmVertex)==20,"Rust/C vertex ABI");
_Static_assert(sizeof(NgxmBatch)==20,"Rust/C batch ABI");
typedef struct Ngxm Ngxm;
Ngxm *ngxm_open(char *error,size_t capacity);
void ngxm_close(Ngxm *g);
const char *ngxm_error(Ngxm *g);
int ngxm_texture_create(Ngxm *g,uint32_t width,uint32_t height,int target,const uint8_t *rgba,size_t bytes,uint32_t *id);
int ngxm_texture_update(Ngxm *g,uint32_t id,uint32_t x,uint32_t y,uint32_t width,uint32_t height,const uint8_t *rgba,size_t bytes);
int ngxm_texture_destroy(Ngxm *g,uint32_t id);
int ngxm_draw(Ngxm *g,uint32_t target,uint32_t width,uint32_t height,const NgxmVertex *vertices,size_t vertex_count,const NgxmBatch *batches,size_t batch_count,const uint8_t clear[4]);
int ngxm_read_rgba(Ngxm *g,uint32_t target,uint32_t width,uint32_t height,uint8_t *rgba,size_t bytes);
int ngxm_video_capture(Ngxm *g,uint32_t target,const void *frame,uint32_t width,uint32_t height,size_t bytes);
int ngxm_present(Ngxm *g);
uint32_t ngxm_buttons(void);
#endif
