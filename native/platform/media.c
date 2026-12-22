/* Thin SDL2 bridge only: shared UI/VM stays in Rust. No user game data embedded. */
#define SDL_MAIN_HANDLED
#include <SDL.h>
#include <SDL_image.h>
#include <SDL_ttf.h>
#include <SDL_mixer.h>
#include <stdint.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "render_work.h"
extern int bg_movie_draw(SDL_Renderer *, int);
extern void bg_movie_stop(void);
extern void bg_native_lifecycle_init(void);
extern void bg_native_lifecycle_quit(void);
extern int bg_native_lifecycle_poll(void);
extern SDL_RWops *bg_asset_rw(const char *path);
extern void bg_pack_close(void);
static SDL_Surface *asset_image(const char *path) {
 SDL_RWops *rw=bg_asset_rw(path);return rw?IMG_Load_RW(rw,1):NULL;
}
static Mix_Chunk *asset_chunk(const char *path) {
 SDL_RWops *rw=bg_asset_rw(path);return rw?Mix_LoadWAV_RW(rw,1):NULL;
}
static SDL_Texture *ui_buttons;
static SDL_Texture *old_scene,*new_scene,*reading_veil,*wait_cursor;
/* UI snapshots never alias story transition targets; 3 x 960 x 544 RGBA (~6 MiB). */
static SDL_Texture *ui_canvas,*ui_history,*ui_from;
static int ui_valid,ui_available;
static int mono_r=-1,mono_g=255,mono_b=255,ambient_r=255,ambient_g=255,ambient_b=255;
static SDL_Window *window;static SDL_Renderer *renderer;static int frame_pace_ms=10;
static int frame_delay_for_flags(Uint32 flags){return (flags&SDL_RENDERER_PRESENTVSYNC)?0:10;}
int bg_title_movie(int kind) { return bg_movie_draw(renderer, kind); }
void bg_title_movie_stop(void) { bg_movie_stop(); }
static TTF_Font *fonts[8][64];static char font_paths[8][1024];static int font_failed[8][64];
static char last_error[2048];
static SDL_GameController *controller;
static Mix_Music *music;static Mix_Chunk *ambient;static Mix_Chunk *effects[4];static int effect_idx;
static char music_path[1024],ambient_path[1024];
static uint32_t ambient_started,ambient_paused_at;static int ambient_paused;
static double ambient_offset,ambient_rotation;static int audio_frequency,audio_channels,audio_frame_bytes;
static SDL_AudioFormat audio_format;
static int focus_audio_suspended,focus_music_paused,focus_channel_paused[8];


typedef struct {SDL_Texture *texture;char key[2048];size_t bytes;uint64_t age;int w,h,luma,ascent;} Cache;
static Cache pictures[64],texts[768];static uint64_t clock_id;static size_t picture_bytes,text_bytes;
static void error(const char *where,const char *why){snprintf(last_error,sizeof(last_error),"%s: %s",where,why?why:"");}
const char *bg_error(void){return last_error;}
static void clear_cache(Cache *cache,int count,size_t *bytes){for(int i=0;i<count;i++){if(cache[i].texture)SDL_DestroyTexture(cache[i].texture);memset(&cache[i],0,sizeof(Cache));}*bytes=0;}
static Cache *reserve(Cache *cache,int count,size_t *used,size_t budget,size_t need){
 while(*used+need>budget){int oldest=-1;for(int i=0;i<count;i++)if(cache[i].texture&&(oldest<0||cache[i].age<cache[oldest].age))oldest=i;if(oldest<0)break;*used-=cache[oldest].bytes;SDL_DestroyTexture(cache[oldest].texture);memset(&cache[oldest],0,sizeof(Cache));}
 for(int i=0;i<count;i++)if(!cache[i].texture)return &cache[i];
 int oldest=0;for(int i=1;i<count;i++)if(cache[i].age<cache[oldest].age)oldest=i;
 *used-=cache[oldest].bytes;SDL_DestroyTexture(cache[oldest].texture);memset(&cache[oldest],0,sizeof(Cache));return &cache[oldest];
}
/* Startup diagnostics must also work with no game fonts, images or audio device. */
int bg_init_diagnostic(void) {
 bg_native_lifecycle_init();
 if (SDL_Init(SDL_INIT_VIDEO | SDL_INIT_GAMECONTROLLER) < 0) {
  error("Diagnostic SDL", SDL_GetError()); SDL_Quit(); return -1;
 }
 window = SDL_CreateWindow("BlueGlass Native - data setup", SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED, 960, 544, SDL_WINDOW_SHOWN);
 renderer = window ? SDL_CreateRenderer(window, -1, SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC) : NULL;
 if (!renderer && window) renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE);
 if (!renderer) {
  error("Diagnostic renderer", SDL_GetError()); if (window) SDL_DestroyWindow(window);
  window = NULL; SDL_Quit(); return -1;
 }
 SDL_RenderSetLogicalSize(renderer, 960, 544);
 SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
 for (int i = 0; i < SDL_NumJoysticks(); ++i) {
  if (SDL_IsGameController(i)) { controller = SDL_GameControllerOpen(i); if (controller) break; }
 }
 return 0;
}
void bg_quit_diagnostic(void) {
 bg_native_lifecycle_quit();
 if (controller) SDL_GameControllerClose(controller);
 controller = NULL;
 SDL_DestroyRenderer(renderer); renderer = NULL;
 SDL_DestroyWindow(window); window = NULL;
 SDL_Quit();
}
int bg_init(const char *root, int packed){
 bg_native_lifecycle_init();
 if(SDL_Init(SDL_INIT_VIDEO|SDL_INIT_AUDIO|SDL_INIT_GAMECONTROLLER)<0){error("SDL_Init",SDL_GetError());SDL_Quit();return -1;}
 if((IMG_Init(IMG_INIT_PNG)&IMG_INIT_PNG)==0||TTF_Init()<0){error("IMG/TTF",SDL_GetError());IMG_Quit();SDL_Quit();return -1;}
 window=SDL_CreateWindow("BlueGlass Native - development",SDL_WINDOWPOS_CENTERED,SDL_WINDOWPOS_CENTERED,960,544,SDL_WINDOW_SHOWN);
 renderer=SDL_CreateRenderer(window,-1,SDL_RENDERER_ACCELERATED|SDL_RENDERER_PRESENTVSYNC|SDL_RENDERER_TARGETTEXTURE);
 if(!renderer)renderer=SDL_CreateRenderer(window,-1,SDL_RENDERER_SOFTWARE);
 if(!window||!renderer){error("Renderer",SDL_GetError());TTF_Quit();IMG_Quit();bg_quit_diagnostic();return -1;}
 SDL_RenderSetLogicalSize(renderer,960,544);SDL_SetRenderDrawBlendMode(renderer,SDL_BLENDMODE_BLEND);
 SDL_RendererInfo render_info;
 frame_pace_ms=SDL_GetRendererInfo(renderer,&render_info)==0?frame_delay_for_flags(render_info.flags):10;
 if(packed)root="@tsipak";
 snprintf(font_paths[0],1024,"%s/fonts/body.ttf",root);snprintf(font_paths[1],1024,"%s/fonts/heading.ttf",root);snprintf(font_paths[2],1024,"%s/fonts/kai.ttf",root);
 snprintf(font_paths[3],1024,"%s/fonts/sans.ttf",root);
 const char *family[]={"jinling-bold.ttf","jinling-fine.ttf","jinwen-title.ttf","jinwen-title-alt.ttf"};
 for(int i=0;i<4;i++){
  snprintf(font_paths[4+i],1024,"%s/fonts/%s",root,family[i]);
 }
 if(Mix_OpenAudio(44100,MIX_DEFAULT_FORMAT,2,1024)<0){error("Audio",Mix_GetError());TTF_Quit();IMG_Quit();bg_quit_diagnostic();return -1;}Mix_AllocateChannels(8);Mix_QuerySpec(&audio_frequency,&audio_format,&audio_channels);audio_frame_bytes=(SDL_AUDIO_BITSIZE(audio_format)/8)*audio_channels;
 // Optional artwork from the user data directory, never required to boot.
 char cursor_path[1024];
 int path_len=snprintf(cursor_path,sizeof(cursor_path),"%s/gui/remake-wait-cursor.png",root);
 if(path_len>=0 && (size_t)path_len<sizeof(cursor_path)){
  SDL_Surface *cursor=asset_image(cursor_path);
  if(cursor){
   if(cursor->w==210&&cursor->h==182)wait_cursor=SDL_CreateTextureFromSurface(renderer,cursor);
   SDL_FreeSurface(cursor);
  }
  if(wait_cursor){
   SDL_SetTextureBlendMode(wait_cursor,SDL_BLENDMODE_BLEND);
  }
 }
 for(int i=0;i<SDL_NumJoysticks();i++){if(SDL_IsGameController(i)){controller=SDL_GameControllerOpen(i);break;}}
 return 0;
}
/* One small atlas shared by all menu footers. Each cell is 48 x 24. */
void bg_button_atlas(const unsigned char *bytes,int size){
 SDL_RWops *rw=SDL_RWFromConstMem(bytes,size);
 if(rw){
  ui_buttons=IMG_LoadTexture_RW(renderer,rw,1);
  if(ui_buttons)SDL_SetTextureBlendMode(ui_buttons,SDL_BLENDMODE_BLEND);
 }
}
int bg_button_icon(int icon,int cx,int y){
 if(!ui_buttons||icon<0||icon>=9)return 0;
 const SDL_Rect src={icon*48,0,48,24},dst={cx-24,y,48,24};
 return SDL_RenderCopy(renderer,ui_buttons,&src,&dst)==0;
}
/* Counters are opt-in: no file/network output or timing work in drawing. */
static BgRenderWork render_work;
static int profile_ui;
void bg_profile_ui(int enabled){profile_ui=enabled;}
void bg_render_work(BgRenderWork *out){*out=render_work;}
#define WORK(field,n) do{if(profile_ui)render_work.field+=(n);}while(0)
static Sint64 SDLCALL font_size(SDL_RWops *rw){return SDL_RWsize(rw->hidden.unknown.data1);}
static Sint64 SDLCALL font_seek(SDL_RWops *rw,Sint64 n,int whence){return SDL_RWseek(rw->hidden.unknown.data1,n,whence);}
static size_t SDLCALL font_read(SDL_RWops *rw,void *out,size_t size,size_t count){
 size_t n=SDL_RWread(rw->hidden.unknown.data1,out,size,count);
 WORK(font_reads,1);WORK(font_read_bytes,n*size);return n;
}
static size_t SDLCALL font_write(SDL_RWops *rw,const void *in,size_t size,size_t count){(void)rw;(void)in;(void)size;(void)count;return 0;}
static int SDLCALL font_close(SDL_RWops *rw){int r=SDL_RWclose(rw->hidden.unknown.data1);SDL_FreeRW(rw);return r;}
static SDL_RWops *font_source(const char *path){
 SDL_RWops *source=bg_asset_rw(path);if(!source)return NULL;
 SDL_RWops *rw=SDL_AllocRW();if(!rw){SDL_RWclose(source);return NULL;}
 rw->type=SDL_RWOPS_UNKNOWN;rw->hidden.unknown.data1=source;
 rw->size=font_size;rw->seek=font_seek;rw->read=font_read;rw->write=font_write;rw->close=font_close;return rw;
}
/* Bounded, renderer-lifetime CPU caches. No font bytes or new GPU textures. */
#define METRIC_SLOTS 1024
#define METRIC_KEY 512
typedef struct {char text[METRIC_KEY];uint32_t hash;int face,size,width,midline,chosen,flags;} Metric;
static Metric metrics[METRIC_SLOTS];
static uint32_t text_hash(const char *s,int face,int size){uint32_t h=2166136261u^(uint32_t)face^((uint32_t)size<<16);while(*s){h^=(unsigned char)*s++;h*=16777619u;}return h?h:1;}
static Metric *metric_for(const char *text,int face,int size){
 if(strlen(text)>=METRIC_KEY)return NULL;
 uint32_t hash=text_hash(text,face,size);unsigned base=hash%METRIC_SLOTS;
 for(unsigned i=0;i<8;i++){
  Metric *m=&metrics[(base+i)%METRIC_SLOTS];
  if(!m->hash){m->hash=hash;m->face=face;m->size=size;memcpy(m->text,text,strlen(text)+1);return m;}
  if(m->hash==hash&&m->face==face&&m->size==size&&!strcmp(m->text,text))return m;
 }
 Metric *m=&metrics[base];memset(m,0,sizeof(*m));m->hash=hash;m->face=face;m->size=size;memcpy(m->text,text,strlen(text)+1);return m;
}
#define GLYPH_SLOTS 4096
typedef struct {TTF_Font *font;uint32_t glyph;int provided;} GlyphCoverage;
static GlyphCoverage glyph_coverage[GLYPH_SLOTS];
static int glyph_provided(TTF_Font *font,uint32_t glyph){
 unsigned base=(unsigned)(((uintptr_t)font>>4)^(glyph*2654435761u))%GLYPH_SLOTS;
 for(unsigned i=0;i<8;i++){
  GlyphCoverage *entry=&glyph_coverage[(base+i)%GLYPH_SLOTS];
  if(!entry->font){WORK(cmap_checks,1);*entry=(GlyphCoverage){font,glyph,TTF_GlyphIsProvided32(font,glyph)};return entry->provided;}
  if(entry->font==font&&entry->glyph==glyph)return entry->provided;
 }
 WORK(cmap_checks,1);int provided=TTF_GlyphIsProvided32(font,glyph);glyph_coverage[base]=(GlyphCoverage){font,glyph,provided};return provided;
}
static TTF_Font *open_font(int id,int size){
 if(id<0||id>=8)return NULL;
 if(size<8)size=8;
 if(size>63)size=63;
 if(!fonts[id][size]&&!font_failed[id][size]){
  SDL_RWops *rw=font_source(font_paths[id]);
  WORK(font_opens,1);
  fonts[id][size]=rw?TTF_OpenFontRW(rw,1,size):NULL;
  font_failed[id][size]=!fonts[id][size];
 }
 return fonts[id][size];
}
static TTF_Font *getfont(int id,int size){TTF_Font *f=open_font(id,size);return f?f:open_font(0,size);}
int bg_has_font(int id){return open_font(id,24)!=NULL;}
static uint32_t utf8next(const unsigned char **str){const unsigned char *s=*str;uint32_t c=*s++;if(c>=0xF0){c=(c&7)<<18;c|=(*s++&63)<<12;c|=(*s++&63)<<6;c|=*s++&63;}else if(c>=0xE0){c=(c&15)<<12;c|=(*s++&63)<<6;c|=*s++&63;}else if(c>=0xC0){c=(c&31)<<6;c|=*s++&63;}*str=s;return c;}
static int covers(TTF_Font *font,const char *text){
 if(!font)return 0;
 const unsigned char *s=(const unsigned char*)text;
 while(*s)if(!glyph_provided(font,utf8next(&s)))return 0;
 return 1;
}
static int choose_font_id(int id,int size,const char *str){
 Metric *m=metric_for(str,id,size);if(m&&(m->flags&4))return m->chosen;
 int selected=id;
 if(!covers(open_font(id,size),str)){
  const int fallback[]={id==6?7:5,5,0,1};int found=0;
  for(int i=0;i<4;i++)if(fallback[i]!=id&&covers(open_font(fallback[i],size),str)){selected=fallback[i];found=1;break;}
  if(!found)selected=open_font(id,size)?id:0;
 }
 if(m){m->chosen=selected;m->flags|=4;}return selected;
}
static TTF_Font *choosefont(int id,int size,const char *str){return getfont(choose_font_id(id,size,str),size);}
int bg_font_actual(int id,const char *str){return choose_font_id(id,24,str);}
const char *bg_font_path(int id){return id>=0&&id<8?font_paths[id]:"";}
const char *bg_font_family(int id){TTF_Font *f=open_font(id,24);const char *name=f?TTF_FontFaceFamilyName(f):NULL;return name?name:"";}
int bg_measure(const char *text,int size,int face){
 Metric *m=metric_for(text,face,size);if(m&&(m->flags&1))return m->width;
 TTF_Font *f=choosefont(face,size,text);int w=0,h=0;
 if(f){WORK(measure_calls,1);if(TTF_SizeUTF8(f,text,&w,&h)==0&&m){m->width=w;m->flags|=1;}}return w;
}
void bg_clear(int r,int g,int b){SDL_SetRenderDrawColor(renderer,r,g,b,255);SDL_RenderClear(renderer);}
void bg_rect(int x,int y,int w,int h,int r,int g,int b,int a){SDL_Rect rect={x,y,w,h};SDL_SetRenderDrawColor(renderer,r,g,b,a);SDL_RenderFillRect(renderer,&rect);}
/* Atlas geometry is the output contract of tools/import_remake_cursor.py. */
int bg_wait_cursor(int x,int y,int w,int h,int frame,int turning){
 if(!wait_cursor)return 0;
 SDL_Rect src={frame%15*14,(frame/15+(turning?7:0))*13,14,13};
 SDL_Rect dst={x,y,w,h};
 SDL_SetTextureAlphaMod(wait_cursor,turning?128:255);
 return SDL_RenderCopy(renderer,wait_cursor,&src,&dst)==0;
}
/* Fixed screen-space grade: equal weight across each row at every text length. */
static float smooth01(float x){x=x<0?0:(x>1?1:x);return x*x*(3-2*x);}
void bg_reading_veil(int alpha){
 if(!reading_veil){
  SDL_Surface *s=SDL_CreateRGBSurfaceWithFormat(0,4,544,32,SDL_PIXELFORMAT_RGBA32);
  if(!s)return;
  for(int y=0;y<544;y++){
   float strength=(0.74f+0.26f*smooth01(y/92.0f))*(1.0f-0.90f*smooth01((y-260)/284.0f));
   unsigned char *p=(unsigned char*)s->pixels+y*s->pitch;
   for(int x=0;x<4;x++,p+=4){p[0]=0;p[1]=0;p[2]=0;p[3]=(Uint8)(255*strength+0.5f);}
  }
  reading_veil=SDL_CreateTextureFromSurface(renderer,s);SDL_FreeSurface(s);
  if(!reading_veil)return;
  SDL_SetTextureBlendMode(reading_veil,SDL_BLENDMODE_BLEND);
  SDL_SetTextureScaleMode(reading_veil,SDL_ScaleModeLinear);
 }
 SDL_SetTextureAlphaMod(reading_veil,(Uint8)alpha);
 const SDL_Rect dst={0,0,960,544};
 SDL_RenderCopy(renderer,reading_veil,NULL,&dst);
}
/* One reusable procedural disc texture. No extra game data or per-frame pixel upload. */
static SDL_Texture *record_texture;
void bg_record(int x,int y,int radius){
 const int side=153;
 if (!record_texture) {
  SDL_Surface *s=SDL_CreateRGBSurfaceWithFormat(0,side,side,32,SDL_PIXELFORMAT_RGBA32);
  if (!s) return;
  for(int py=0;py<side;py++)for(int px=0;px<side;px++){
   const double d=hypot((double)(px-76),(double)(py-76));
   Uint8 *out=(Uint8 *)s->pixels+py*s->pitch+4*px;
   int ink=(d>74 || (d>20 && ((int)d%4)==0) || (d>16 && d<17.5) || (d>3 && d<4.2));
   out[0]=ink?48:10;out[1]=ink?87:21;out[2]=ink?129:38;
   out[3]=d<=75.0?255:(d>=76.0?0:(Uint8)((76.0-d)*255));
  }
  record_texture=SDL_CreateTextureFromSurface(renderer,s);SDL_FreeSurface(s);
  if (!record_texture) return;
  SDL_SetTextureBlendMode(record_texture,SDL_BLENDMODE_BLEND);
 }
 SDL_Rect bounds={x-radius,y-radius,radius*2,radius*2};
 SDL_RenderCopy(renderer,record_texture,NULL,&bounds);
}
void bg_line(int x,int y,int w,int r,int g,int b,int a){SDL_SetRenderDrawColor(renderer,r,g,b,a);SDL_RenderDrawLine(renderer,x,y,x+w,y);}
static void draw_text(const char *text,int x,int y,int size,int face,int r,int g,int b,int outline,int alpha,int baseline){
 if(!text||!text[0])return;
 char key[2048];snprintf(key,sizeof(key),"%d:%d:%d:%s",size,face,outline,text);Cache *item=NULL;
 for(int i=0;i<768;i++)if(texts[i].texture&&!strcmp(texts[i].key,key)){item=&texts[i];break;}
 if(!item){
  TTF_Font *font=choosefont(face,size,text);if(!font){error("font",TTF_GetError());return;}
  SDL_Color color={255,255,255,255};
  WORK(rasterizations,1);TTF_SetFontOutline(font,outline);SDL_Surface *surface=TTF_RenderUTF8_Blended(font,text,color);TTF_SetFontOutline(font,0);
  if(!surface){error("text",TTF_GetError());return;}
  size_t bytes=(size_t)surface->w*surface->h*4;
  if(bytes>8*1024*1024){SDL_FreeSurface(surface);return;}
  SDL_Texture *texture=SDL_CreateTextureFromSurface(renderer,surface);
  if(!texture){SDL_FreeSurface(surface);error("text texture",SDL_GetError());return;}
  item=reserve(texts,768,&text_bytes,8*1024*1024,bytes);item->texture=texture;item->w=surface->w;item->h=surface->h;item->ascent=TTF_FontAscent(font);item->bytes=bytes;snprintf(item->key,sizeof(item->key),"%s",key);text_bytes+=bytes;SDL_FreeSurface(surface);
 }
 item->age=++clock_id;WORK(text_draws,1);SDL_SetTextureColorMod(item->texture,r,g,b);SDL_SetTextureAlphaMod(item->texture,alpha);
 SDL_Rect dst={x-outline,y-outline-(baseline?item->ascent:0),item->w,item->h};SDL_RenderCopy(renderer,item->texture,NULL,&dst);
}
/* Keep the preferred UI face for the covered part of a caption. Only a missing
 * glyph (not an entire line) uses a fallback. Measure and draw the same runs. */
static int ui_text(const char *text,int x,int y,int size,int face,int r,int g,int b,int baseline,int draw,int outline){
 TTF_Font *primary=open_font(face,size);
 if((face!=4&&face!=7)||!primary||covers(primary,text)||strlen(text)>=2048){
  if(draw){draw_text(text,x,y,size,face,r,g,b,outline,255,baseline);return 0;}
  return bg_measure(text,size,face);
 }
 if(!baseline)y+=TTF_FontAscent(primary);
 int advance=0;
 const unsigned char *start=(const unsigned char*)text;
 while(*start){
  const unsigned char *end=start;
  utf8next(&end);
  char run[2048];
  size_t len=end-start;
  memcpy(run,start,len);run[len]=0;
  int chosen=choose_font_id(face,size,run);
  while(*end){
   const unsigned char *next=end;
   Uint32 glyph=utf8next(&next);
   if(chosen==face){if(!primary||!glyph_provided(primary,glyph))break;}
   else break; /* An isolated missing glyph never changes neighboring glyphs. */
   end=next;
  }
  len=end-start;memcpy(run,start,len);run[len]=0;
  if(draw)draw_text(run,x+advance,y,size,chosen,r,g,b,outline,255,1);
  advance+=bg_measure(run,size,chosen);
  start=end;
 }
 return advance;
}
int bg_text_midline(const char *text,int size,int face){
 Metric *metric=metric_for(text,face,size);if(metric&&(metric->flags&2))return metric->midline;
 TTF_Font *primary=open_font(face,size),*whole=choosefont(face,size,text);
 int split=(face==4||face==7)&&primary&&!covers(primary,text)&&strlen(text)<2048;
 int lo=0,hi=0,found=0;
 const unsigned char *rest=(const unsigned char*)text;
 while(*rest){
  const unsigned char *start=rest;
  Uint32 glyph=utf8next(&rest);
  TTF_Font *font=whole;
  if(split){
   char ch[5];size_t len=rest-start;memcpy(ch,start,len);ch[len]=0;
   font=choosefont(face,size,ch);
  }
  int minx,maxx,miny,maxy;
  WORK(metric_calls,1);
  if(font&&TTF_GlyphMetrics32(font,glyph,&minx,&maxx,&miny,&maxy,NULL)==0&&minx<maxx&&miny<maxy){
   if(!found||miny<lo)lo=miny;
   if(!found||maxy>hi)hi=maxy;
   found=1;
  }
 }
 int result=found?(lo+hi+1)/2:size/3;metric=metric_for(text,face,size);if(metric){metric->midline=result;metric->flags|=2;}return result;
}
int bg_ui_measure(const char *text,int size,int face){return ui_text(text,0,0,size,face,0,0,0,0,0,0);}
void bg_text(const char *text,int x,int y,int size,int face,int r,int g,int b){ui_text(text,x,y,size,face,r,g,b,0,1,0);}
void bg_baseline_text(const char *text,int x,int y,int size,int face,int r,int g,int b){ui_text(text,x,y,size,face,r,g,b,1,1,0);}
void bg_title_text(const char *text,int x,int y,int size,int face){
 /* Reuse the regular cached glyphs and fallback rules. Only the glyph silhouette changes. */
 ui_text(text,x,y,size,face,20,47,84,0,1,1);
 ui_text(text,x,y,size,face,255,246,213,0,1,0);
}
void bg_story_glyph(const char *text,int x,int y,int size,int face,int r,int g,int b,int outline,int alpha){
 if(outline>0)draw_text(text,x,y,size,face,12,10,14,outline,alpha,1);
 draw_text(text,x,y,size,face,r,g,b,0,alpha,1);
}
/* Sample the filtered image once at upload, from the interior where text is read.
   Use no GPU readback or extra render target. */
static int reading_luma(const SDL_Surface *s){
 unsigned int sum=0;
 for(int row=0;row<12;row++){
  int y=s->h*(24+row*9)/192;
  for(int col=0;col<16;col++){
   int x=s->w*(28+col*9)/192;
   const Uint8 *p=(const Uint8*)s->pixels+y*s->pitch+x*4;
   sum+=(p[0]*54+p[1]*183+p[2]*19)*p[3]/255;
  }
 }
 return (sum+16*12*128)/(16*12*256);
}
static int draw_image(const unsigned char *png,int bytes,const char *path,int x,int y,int w,int h,int alpha,int mode,int *luma){
 char key[2048];snprintf(key,sizeof(key),"%d:%d:%d:%d:%d:%d:%s",mono_r,mono_g,mono_b,ambient_r,ambient_g,ambient_b,path);
 Cache *item=NULL;for(int i=0;i<64;i++)if(pictures[i].texture&&!strcmp(pictures[i].key,key)){item=&pictures[i];break;}
 if(!item){
  WORK(image_loads,1);
  SDL_Surface *loaded;
  if(png){
   SDL_RWops *rw=SDL_RWFromConstMem(png,bytes);
   loaded=rw?IMG_Load_RW(rw,1):NULL;
  }else loaded=asset_image(path);
  if(!loaded){error(path,IMG_GetError());return -1;}
  SDL_Surface *surface=SDL_ConvertSurfaceFormat(loaded,SDL_PIXELFORMAT_RGBA32,0);SDL_FreeSurface(loaded);if(!surface)return -1;
  size_t bytes=surface->w*surface->h*4;if(bytes>32*1024*1024){SDL_FreeSurface(surface);error(path,"image exceeds texture budget");return -1;}
  if(mono_r>=0||ambient_r!=255||ambient_g!=255||ambient_b!=255){
   SDL_LockSurface(surface);
   for(int row=0;row<surface->h;row++){unsigned char *pixel=(unsigned char*)surface->pixels+row*surface->pitch;
    for(int col=0;col<surface->w;col++,pixel+=4){
     int r=pixel[0]*ambient_r/255,g=pixel[1]*ambient_g/255,b=pixel[2]*ambient_b/255;
     if(mono_r>=0){int gray=(r*299+g*587+b*114)/1000;r=gray*mono_r/255;g=gray*mono_g/255;b=gray*mono_b/255;}
     pixel[0]=r;pixel[1]=g;pixel[2]=b;
    }
   }SDL_UnlockSurface(surface);
  }
  item=reserve(pictures,64,&picture_bytes,32*1024*1024,bytes);item->texture=SDL_CreateTextureFromSurface(renderer,surface);item->w=surface->w;item->h=surface->h;item->luma=reading_luma(surface);item->bytes=bytes;snprintf(item->key,sizeof(item->key),"%s",key);picture_bytes+=bytes;SDL_FreeSurface(surface);
 }
 item->age=++clock_id;SDL_SetTextureBlendMode(item->texture,SDL_BLENDMODE_BLEND);SDL_SetTextureAlphaMod(item->texture,alpha);
 if(png)SDL_SetTextureScaleMode(item->texture,SDL_ScaleModeLinear);
 SDL_Rect dst={x,y,w,h},src={0,0,item->w,item->h};
 if(mode==1){double scale=(double)w/item->w;if((double)h/item->h<scale)scale=(double)h/item->h;dst.w=item->w*scale;dst.h=item->h*scale;dst.x+=(w-dst.w)/2;dst.y+=(h-dst.h)/2;}
 if(mode==2){double aspect=(double)w/h;if((double)item->w/item->h>aspect){src.w=item->h*aspect;src.x=(item->w-src.w)/2;}else{src.h=item->w/aspect;src.y=(item->h-src.h)/2;}}
 SDL_RenderCopy(renderer,item->texture,&src,&dst);
 if(luma)*luma=item->luma;
 return 0;
}
int bg_image(const unsigned char *png,int bytes,const char *path,int x,int y,int w,int h,int alpha,int mode){
 return draw_image(png,bytes,path,x,y,w,h,alpha,mode,NULL);
}
int bg_stage_image(const char *path,int x,int y,int w,int h,int mode){
 int luma;
 return draw_image(NULL,0,path,x,y,w,h,255,mode,&luma)<0?-1:luma;
}
void bg_present(void){SDL_RenderPresent(renderer);}
void bg_frame_pace(void){if(frame_pace_ms)SDL_Delay(frame_pace_ms);}
#ifdef BG_TEST_INPUT
int bg_test_frame_pace_ms(int flags){return frame_delay_for_flags((Uint32)flags);}
#endif
void bg_delay(int ms){SDL_Delay(ms);}
uint32_t bg_ticks(void){return SDL_GetTicks();}
int bg_screenshot(const char *path){SDL_Surface *s=SDL_CreateRGBSurfaceWithFormat(0,960,544,32,SDL_PIXELFORMAT_RGBA32);if(!s)return -1;if(SDL_RenderReadPixels(renderer,NULL,SDL_PIXELFORMAT_RGBA32,s->pixels,s->pitch)<0){SDL_FreeSurface(s);return -1;}int result=IMG_SavePNG(s,path);SDL_FreeSurface(s);return result;}
#if defined(BG_TEST_INPUT)
/* Shared by production Vita input and the threshold regression test. */
static int touch_swipe_right(int dx,int dy){return dx>=120&&abs(dy)<=90;}
typedef struct {int active,consumed,id,x,y;} BgTouchState;
/* A contact is consumed until all fingers lift; never reinterpret its tail as a tap. */
static int touch_sample(BgTouchState *state,int pressed,int id,int tx,int ty,int *x,int *y){
 if(pressed){
  if(!state->active){state->x=tx;state->y=ty;state->id=id;state->active=1;state->consumed=0;}
  else if(id!=state->id){state->consumed=1;}
  else if(!state->consumed&&touch_swipe_right(tx-state->x,ty-state->y)){
   state->consumed=1;return 19;
  }
 }else if(state->active){
  int tap=!state->consumed;state->active=0;state->consumed=0;
  if(tap){*x=state->x;*y=state->y;return 14;}
 }
 return 0;
}
#endif
/* 1..4 directions, 5 confirm(lower face),6 back(right face),7 Start,8/9 shoulders,
   10 auto,11 skip,12 history,13 quit,14 touch,19 right-swipe rollback. Rust owns confirm swap. */
/* Native controls and SDL lifecycle events share one arbitration boundary. */
static int bg_poll_sources(int *x,int *y,int native_controls,int native_code,int title_hover){
 if(native_code)return native_code;
 SDL_Event e;while(SDL_PollEvent(&e)){
#ifdef BG_TEST_INPUT
 if(e.type==SDL_USEREVENT&&e.user.code==19)return 19;
#endif
 if(e.type==SDL_QUIT)return 13;
 if(e.type==SDL_WINDOWEVENT){if(e.window.event==SDL_WINDOWEVENT_FOCUS_LOST||e.window.event==SDL_WINDOWEVENT_MINIMIZED)return 15;if(e.window.event==SDL_WINDOWEVENT_FOCUS_GAINED||e.window.event==SDL_WINDOWEVENT_RESTORED)return 16;}
 if(e.type==SDL_APP_WILLENTERBACKGROUND||e.type==SDL_APP_DIDENTERBACKGROUND)return 15;
 if(e.type==SDL_APP_DIDENTERFOREGROUND)return 16;
 if(e.type==SDL_CONTROLLERDEVICEADDED&&!controller&&SDL_IsGameController(e.cdevice.which)){controller=SDL_GameControllerOpen(e.cdevice.which);}
 if(e.type==SDL_CONTROLLERDEVICEREMOVED&&controller&&SDL_JoystickInstanceID(SDL_GameControllerGetJoystick(controller))==e.cdevice.which){SDL_GameControllerClose(controller);controller=NULL;}
 /* On Vita, sceCtrl owns buttons and repeat timing. SDL reports the same pad;
    drain its duplicate events, but keep lifecycle/keyboard/mouse handling. */
 if(native_controls&&e.type==SDL_CONTROLLERBUTTONDOWN)continue;
 if(e.type==SDL_CONTROLLERBUTTONDOWN){switch(e.cbutton.button){case SDL_CONTROLLER_BUTTON_DPAD_UP:return 1;case SDL_CONTROLLER_BUTTON_DPAD_DOWN:return 2;case SDL_CONTROLLER_BUTTON_DPAD_LEFT:return 3;case SDL_CONTROLLER_BUTTON_DPAD_RIGHT:return 4;case SDL_CONTROLLER_BUTTON_A:return 5;case SDL_CONTROLLER_BUTTON_B:return 6;case SDL_CONTROLLER_BUTTON_START:return 7;case SDL_CONTROLLER_BUTTON_LEFTSHOULDER:return 8;case SDL_CONTROLLER_BUTTON_RIGHTSHOULDER:return 9;case SDL_CONTROLLER_BUTTON_X:return 10;case SDL_CONTROLLER_BUTTON_BACK:return 11;case SDL_CONTROLLER_BUTTON_Y:return 12;default:break;}}
 if(e.type==SDL_KEYDOWN&&e.key.repeat&&e.key.keysym.sym!=SDLK_UP&&e.key.keysym.sym!=SDLK_DOWN&&e.key.keysym.sym!=SDLK_LEFT&&e.key.keysym.sym!=SDLK_RIGHT)continue;
 if(e.type==SDL_KEYDOWN){switch(e.key.keysym.sym){case SDLK_UP:return 1;case SDLK_DOWN:return 2;case SDLK_LEFT:return 3;case SDLK_RIGHT:return 4;case SDLK_RETURN:case SDLK_z:return 5;case SDLK_ESCAPE:case SDLK_x:return 6;case SDLK_TAB:return 7;case SDLK_F5:return 17;case SDLK_F9:return 18;case SDLK_q:return 8;case SDLK_e:return 9;case SDLK_a:return 10;case SDLK_s:return 11;case SDLK_h:return 12;default:break;}}
 if(title_hover&&e.type==SDL_MOUSEMOTION&&e.motion.which!=SDL_TOUCH_MOUSEID){*x=e.motion.x;*y=e.motion.y;return 20;}
 if(e.type==SDL_MOUSEBUTTONDOWN){*x=e.button.x;*y=e.button.y;return 14;}
 }
 return 0;
}
int bg_slot_direction_held(void){
 const Uint8 *keys=SDL_GetKeyboardState(NULL);
 return keys[SDL_SCANCODE_UP] || keys[SDL_SCANCODE_DOWN] || (controller &&
  (SDL_GameControllerGetButton(controller,SDL_CONTROLLER_BUTTON_DPAD_UP) ||
   SDL_GameControllerGetButton(controller,SDL_CONTROLLER_BUTTON_DPAD_DOWN)));
}
int bg_poll(int *x,int *y,int title_hover){
 int lifecycle=bg_native_lifecycle_poll();if(lifecycle)return lifecycle;
 return bg_poll_sources(x,y,0,0,title_hover);
}
#ifdef BG_TEST_INPUT
int bg_test_poll_vita(int native_code){int x=0,y=0;return bg_poll_sources(&x,&y,1,native_code,0);}
#endif
int bg_music(const char *path,int fade_ms){
 if(!path[0]){
  if(fade_ms==0){Mix_HaltMusic();music_path[0]=0;return 0;}
  if(music_path[0]){music_path[0]=0;Mix_FadeOutMusic(fade_ms);}return 0;
 }
 if(!strcmp(music_path,path)&&Mix_PlayingMusic())return 0;
 SDL_RWops *rw=bg_asset_rw(path);
 Mix_Music *next=rw?Mix_LoadMUS_RW(rw,1):NULL;
 if(!next){error(path,Mix_GetError());return -1;}
 Mix_HaltMusic();if(music)Mix_FreeMusic(music);
 music=next;music_path[0]=0;
 if(Mix_FadeInMusic(music,-1,fade_ms)<0){error("music play",Mix_GetError());return -1;}
 snprintf(music_path,1024,"%s",path);return 0;
}
int bg_ambient_fade(const char *path,int fade_ms){
 if(!path[0]){
  if(fade_ms==0){Mix_HaltChannel(0);ambient_path[0]=0;return 0;}
  if(ambient_path[0]){ambient_path[0]=0;Mix_FadeOutChannel(0,fade_ms);}return 0;
 }
 if(!strcmp(ambient_path,path)&&Mix_Playing(0))return 0;
 Mix_Chunk *next=asset_chunk(path);
 if(!next){error(path,Mix_GetError());return -1;}
 if(next->alen>8*1024*1024){Mix_FreeChunk(next);error(path,"ambient exceeds budget");return -1;}
 Mix_HaltChannel(0);if(ambient)Mix_FreeChunk(ambient);
 ambient=next;ambient_path[0]=0;
 if(Mix_FadeInChannel(0,ambient,-1,fade_ms)<0){error("ambient play",Mix_GetError());return -1;}
 snprintf(ambient_path,1024,"%s",path);ambient_started=SDL_GetTicks();ambient_paused=0;ambient_offset=ambient_rotation=0;return 0;
}
int bg_ambient_active(void){return ambient&&ambient_path[0]&&Mix_Playing(0);}
int bg_ambient(const char *path){return bg_ambient_fade(path,0);}
double bg_ambient_position(void){
 if(!ambient||!ambient_path[0]||!Mix_Playing(0)||audio_frequency<=0||audio_frame_bytes<=0)return 0;
 double duration=(double)ambient->alen/(audio_frequency*audio_frame_bytes);
 uint32_t now=ambient_paused?ambient_paused_at:SDL_GetTicks();
 return duration>0?fmod(ambient_offset+(uint32_t)(now-ambient_started)/1000.0,duration):0;
}
static void reverse_bytes(Uint8 *p,size_t n){for(size_t i=0;i<n/2;i++){Uint8 t=p[i];p[i]=p[n-i-1];p[n-i-1]=t;}}
int bg_ambient_seek(double position){
 if(!isfinite(position)||position<0){error("ambient seek","Invalid position");return -1;}
 if(!ambient||!ambient_path[0]||audio_frequency<=0||audio_frame_bytes<=0){error("ambient seek","No ambient track");return -1;}
 size_t frames=ambient->alen/audio_frame_bytes;if(!frames){error("ambient seek","Empty PCM track");return -1;}
 size_t target=(size_t)(fmod(position,(double)frames/audio_frequency)*audio_frequency);
 size_t current=(size_t)(ambient_rotation*audio_frequency+0.5)%frames;
 size_t shift=((target+frames-current)%frames)*audio_frame_bytes;size_t bytes=frames*audio_frame_bytes;
 Mix_HaltChannel(0);
 if(shift){reverse_bytes(ambient->abuf,shift);reverse_bytes(ambient->abuf+shift,bytes-shift);reverse_bytes(ambient->abuf,bytes);}
 ambient_rotation=ambient_offset=(double)target/audio_frequency;ambient_started=SDL_GetTicks();ambient_paused=0;
 if(Mix_PlayChannel(0,ambient,-1)<0){error("ambient seek playback",Mix_GetError());return -1;}return 0;
}
int bg_music_seek(double position){
 if(!isfinite(position)||position<0){error("music seek","Invalid position");return -1;}
 if(!music||!music_path[0]){error("music seek","No music track");return -1;}
 double duration=Mix_MusicDuration(music);if(duration>0)position=fmod(position,duration);
 if(Mix_SetMusicPosition(position)<0){error("music seek",Mix_GetError());return -1;}return 0;
}
int bg_restore_loops(const char *mp,const char *ap,double music_pos,double ambient_pos){
 Mix_HaltMusic();music_path[0]=0;Mix_HaltChannel(0);ambient_path[0]=0;
 if(bg_music(mp,0)<0||bg_ambient_fade(ap,0)<0)return -1;
 if(mp[0]&&music_pos>=0&&bg_music_seek(music_pos)<0)return -1;
 if(ap[0]&&ambient_pos>=0&&bg_ambient_seek(ambient_pos)<0)return -1;
 return 0;
}
int bg_effect(const char *path){
 Mix_Chunk *next=asset_chunk(path);
 if(!next){error(path,Mix_GetError());return -1;}
 if(next->alen>8*1024*1024){Mix_FreeChunk(next);error(path,"effect exceeds budget");return -1;}
 int i=-1;for(int ch=1;ch<=4;ch++)if(!Mix_Playing(ch)){i=ch-1;break;}
 if(i<0)i=(int)(effect_idx++%4);
 Mix_HaltChannel(i+1);if(effects[i])Mix_FreeChunk(effects[i]);effects[i]=next;
 if(Mix_PlayChannel(i+1,effects[i],0)<0){error("effect play",Mix_GetError());return -1;}return 0;
}
void bg_audio_control(int code,double value);
void bg_audio_focus(int resume){
 if(!resume){
  if(focus_audio_suspended)return;
  focus_audio_suspended=1;focus_music_paused=Mix_PausedMusic();
  for(int ch=0;ch<8;ch++)focus_channel_paused[ch]=Mix_Paused(ch);
  bg_audio_control(2,0);bg_audio_control(6,0);
 }else if(focus_audio_suspended){
  focus_audio_suspended=0;
  if(!focus_music_paused)Mix_ResumeMusic();
  bg_audio_control(7,0);
  for(int ch=0;ch<8;ch++)if(focus_channel_paused[ch])Mix_Pause(ch);
 }
}
void bg_audio_control(int code,double value){switch(code){case 0:Mix_VolumeMusic(value*128);break;case 1:Mix_Volume(-1,value*128);break;case 2:Mix_PauseMusic();break;case 3:Mix_ResumeMusic();break;case 4:bg_music_seek(value);break;case 5:for(int ch=1;ch<=4;ch++)Mix_HaltChannel(ch);break;case 6:if(!ambient_paused){ambient_paused_at=SDL_GetTicks();ambient_paused=1;}Mix_Pause(-1);break;case 7:if(ambient_paused){ambient_started+=SDL_GetTicks()-ambient_paused_at;ambient_paused=0;}Mix_Resume(-1);break;}}
const char *bg_music_path(void){return music&&music_path[0]&&Mix_PlayingMusic()?music_path:"";}
int bg_music_paused(void){return Mix_PausedMusic();}
int bg_ambient_paused(void){return Mix_Paused(0);}
void bg_pause_ambient(int pause){
 if(pause){if(!ambient_paused){ambient_paused_at=SDL_GetTicks();ambient_paused=1;}Mix_Pause(0);}
 else{if(ambient_paused){ambient_started+=SDL_GetTicks()-ambient_paused_at;ambient_paused=0;}Mix_Resume(0);}
}
int bg_music_active(void){return music&&music_path[0]&&Mix_PlayingMusic();}
double bg_music_duration(void){return music&&music_path[0]?Mix_MusicDuration(music):-1.0;}
double bg_music_position(void){return music&&music_path[0]?Mix_GetMusicPosition(music):0;}
void bg_stats(size_t *images,size_t *text){*images=picture_bytes;*text=text_bytes;}
void bg_quit(void){
 bg_native_lifecycle_quit();
 bg_movie_stop();
 if(ui_buttons)SDL_DestroyTexture(ui_buttons);
 ui_buttons=NULL;
 if(wait_cursor)SDL_DestroyTexture(wait_cursor);
 wait_cursor=NULL;
 if(reading_veil)SDL_DestroyTexture(reading_veil);
 reading_veil=NULL;
 if(ui_canvas)SDL_DestroyTexture(ui_canvas);
 if(ui_history)SDL_DestroyTexture(ui_history);
 if(ui_from)SDL_DestroyTexture(ui_from);
 ui_canvas=ui_history=ui_from=NULL;ui_valid=ui_available=0;
if(record_texture){SDL_DestroyTexture(record_texture);record_texture=NULL;}if(controller){SDL_GameControllerClose(controller);controller=NULL;}if(old_scene)SDL_DestroyTexture(old_scene);if(new_scene)SDL_DestroyTexture(new_scene);old_scene=new_scene=NULL;clear_cache(pictures,64,&picture_bytes);clear_cache(texts,768,&text_bytes);Mix_HaltMusic();if(music)Mix_FreeMusic(music);music=NULL;music_path[0]=0;Mix_HaltChannel(-1);if(ambient)Mix_FreeChunk(ambient);ambient=NULL;ambient_path[0]=0;ambient_paused=0;focus_audio_suspended=0;for(int i=0;i<4;i++){if(effects[i])Mix_FreeChunk(effects[i]);effects[i]=NULL;}for(int j=0;j<8;j++)for(int i=0;i<64;i++){if(fonts[j][i])TTF_CloseFont(fonts[j][i]);fonts[j][i]=NULL;font_failed[j][i]=0;}memset(metrics,0,sizeof(metrics));memset(glyph_coverage,0,sizeof(glyph_coverage));Mix_CloseAudio();TTF_Quit();IMG_Quit();bg_pack_close();SDL_DestroyRenderer(renderer);SDL_DestroyWindow(window);SDL_Quit();}/* Captured scene transition, no text/UI in the targets. */
static SDL_Rect stage_clip;
void bg_stage_clip(int enabled,int x,int y,int w,int h){stage_clip=(SDL_Rect){x,y,w,h};SDL_RenderSetClipRect(renderer,enabled?&stage_clip:NULL);}
static SDL_Texture *scene_target(void){SDL_Texture *t=SDL_CreateTexture(renderer,SDL_PIXELFORMAT_RGBA8888,SDL_TEXTUREACCESS_TARGET,960,544);if(t)SDL_SetTextureBlendMode(t,SDL_BLENDMODE_BLEND);return t;}
/* Begin/end exactly one frame, no delay, event polling or audio side effects. */
int bg_ui_begin(int changed,int modal){
 if(!ui_canvas)ui_canvas=scene_target();
 if(!ui_history)ui_history=scene_target();
 if(!ui_from)ui_from=scene_target();
 ui_available=ui_canvas&&ui_history&&ui_from;
 if(!ui_available){SDL_SetRenderTarget(renderer,NULL);return 0;}
 if(changed&&ui_valid){SDL_Texture *swap=ui_from;ui_from=ui_history;ui_history=swap;}
 SDL_RenderSetClipRect(renderer,NULL);
 WORK(ui_passes,1);
 if(SDL_SetRenderTarget(renderer,ui_canvas)<0){ui_available=0;SDL_SetRenderTarget(renderer,NULL);return 0;}
 if(modal){
  SDL_SetRenderDrawColor(renderer,6,22,76,255);SDL_RenderClear(renderer);
  if(ui_valid)SDL_RenderCopy(renderer,ui_from,NULL,NULL);
  SDL_SetRenderDrawColor(renderer,2,10,30,165);SDL_RenderFillRect(renderer,NULL);
 }
 return 1;
}
/* Style IDs mirror Rust ui_motion::Style. No extra render targets. */
static void ui_layer(SDL_Texture *texture,int alpha,const SDL_Rect *src,const SDL_Rect *dest){
 WORK(ui_copies,1);SDL_SetTextureAlphaMod(texture,(Uint8)alpha);
 SDL_RenderCopy(renderer,texture,src,dest);
 SDL_SetTextureAlphaMod(texture,255);
}
void bg_ui_end_styled(int alpha,int offset,int style,const int *geometry,const char *artwork){
 if(!ui_available){SDL_SetRenderTarget(renderer,NULL);return;}
 if(!ui_valid||alpha==255){
  SDL_RenderSetClipRect(renderer,NULL);
  SDL_SetRenderTarget(renderer,NULL);ui_layer(ui_canvas,255,NULL,NULL);
  SDL_Texture *swap=ui_history;ui_history=ui_canvas;ui_canvas=swap;ui_valid=1;return;
 }
 WORK(ui_passes,1);
 if(SDL_SetRenderTarget(renderer,ui_history)<0){
  SDL_SetRenderTarget(renderer,NULL);ui_layer(ui_canvas,255,NULL,NULL);ui_valid=0;ui_available=0;return;
 }
 SDL_RenderSetClipRect(renderer,NULL);
 SDL_SetRenderDrawColor(renderer,6,22,76,255);SDL_RenderClear(renderer);
 if(!ui_valid||alpha==255){ui_layer(ui_canvas,255,NULL,NULL);}
 else if(style==1){
  /* Category/page content moves within its band only. Header and the single
     footer belong to the new canvas even on the first frame, never doubled. */
  const SDL_Rect band={0,80,960,416};SDL_Rect dst=band;dst.x+=offset;
  ui_layer(ui_canvas,255,NULL,NULL);
  SDL_RenderSetClipRect(renderer,&band);
  ui_layer(ui_from,255,&band,&band);
  if(alpha)ui_layer(ui_canvas,alpha,&band,&dst);
  SDL_RenderSetClipRect(renderer,NULL);
 }
 else if(alpha==0){ui_layer(ui_from,255,NULL,NULL);}
 else if((style==5||style==6)&&geometry&&artwork){
  int opening=style==5;
  SDL_Rect dst={geometry[0],geometry[1],geometry[2],geometry[3]};
  if(opening){
   ui_layer(ui_from,255,NULL,NULL);
   SDL_SetRenderDrawColor(renderer,6,14,34,(Uint8)(alpha*160/255));SDL_RenderFillRect(renderer,NULL);
   bg_image(NULL,0,artwork,dst.x,dst.y,dst.w,dst.h,160+alpha*95/255,0);
   if(alpha>181)ui_layer(ui_canvas,(alpha-181)*255/74,NULL,NULL);
  }else{
   ui_layer(ui_canvas,255,NULL,NULL);
   if(alpha<86)ui_layer(ui_from,(86-alpha)*255/86,NULL,NULL);
   bg_image(NULL,0,artwork,dst.x,dst.y,dst.w,dst.h,255-alpha*alpha/255,0);
  }
 }else{
  ui_layer(ui_from,255,NULL,NULL);
  ui_layer(ui_canvas,alpha,NULL,NULL);
  if(style>=1&&style<=3 && offset){
   const SDL_Rect band={0,80,960,416};
   SDL_Rect dst=band;
   SDL_RenderSetClipRect(renderer,&band);
   if(style==3){
    ui_layer(ui_canvas,255,&band,&band);dst.y+=offset;
    ui_layer(ui_from,255-alpha,&band,&dst);
   }else{
    ui_layer(ui_from,255,&band,&band);
    if(style==1) dst.x+=offset; else dst.y+=offset;
    ui_layer(ui_canvas,alpha,&band,&dst);
   }
   SDL_RenderSetClipRect(renderer,NULL);
  }
 }
 SDL_SetRenderTarget(renderer,NULL);ui_layer(ui_history,255,NULL,NULL);ui_valid=1;
}
int bg_transition_begin(void){if(!old_scene)old_scene=scene_target();if(!new_scene)new_scene=scene_target();if(!old_scene||!new_scene){error("Transition target",SDL_GetError());return -1;}return SDL_SetRenderTarget(renderer,old_scene);}
void bg_transition_new(void){SDL_SetRenderTarget(renderer,new_scene);}
static void clear_transition_output(void) {
 SDL_SetRenderTarget(renderer, NULL);
 SDL_RenderSetClipRect(renderer, NULL);
 SDL_SetRenderDrawColor(renderer, 0, 0, 0, 255);
 SDL_RenderClear(renderer);
 SDL_SetTextureAlphaMod(old_scene, 255);
 SDL_SetTextureAlphaMod(new_scene, 255);
}
void bg_transition_frame(double p) {
 clear_transition_output();
 p = p < 0 ? 0 : (p > 1 ? 1 : p);
 SDL_RenderCopy(renderer, old_scene, NULL, NULL);
 SDL_SetTextureAlphaMod(new_scene, (Uint8)(255 * p));
 SDL_RenderCopy(renderer, new_scene, NULL, NULL);
 SDL_SetTextureAlphaMod(new_scene, 255);
}
static void copy_alpha_rect(const SDL_Rect *rect, Uint8 alpha) {
 if (!alpha) return;
 SDL_SetTextureAlphaMod(new_scene, alpha);
 SDL_RenderCopy(renderer, new_scene, rect, rect);
}
static const SDL_Rect center_playfield = {120, 2, 720, 540};
static void draw_transition_border(Uint8 alpha, int copy_old) {
 const SDL_Rect outside[] = {{0,0,120,544},{840,0,120,544},{120,0,720,2},{120,542,720,2}};
 SDL_SetTextureAlphaMod(new_scene, alpha);
 for (size_t i = 0; i < sizeof(outside)/sizeof(outside[0]); ++i) {
  if (copy_old) SDL_RenderCopy(renderer, old_scene, &outside[i], &outside[i]);
  if (alpha) SDL_RenderCopy(renderer, new_scene, &outside[i], &outside[i]);
 }
 SDL_SetTextureAlphaMod(new_scene, 255);
}
/* The layer travels one full master extent, but pillars are never its source pixels.
   Solid stages cover master; 4:3 artwork contributes only the center playfield. */
void bg_transition_scroll_frame(int dx, int dy, int pillars_alpha, int old_full, int new_full) {
 clear_transition_output();
 SDL_Rect master = {0, 0, 960, 544};
 SDL_Rect old_src = master, new_src = master;
 if (pillars_alpha >= 0) {
  draw_transition_border((Uint8)pillars_alpha, 1);
  SDL_RenderSetClipRect(renderer, &center_playfield);
  master.y = 2;
  master.h = 540;
  old_src = old_full ? master : center_playfield;
  new_src = new_full ? master : center_playfield;
 }
 const SDL_Rect old_dst = {old_src.x + dx, old_src.y + dy, old_src.w, old_src.h};
 const SDL_Rect new_dst = {
  new_src.x + dx + (dx < 0 ? master.w : (dx > 0 ? -master.w : 0)),
  new_src.y + dy + (dy < 0 ? master.h : (dy > 0 ? -master.h : 0)),
  new_src.w, new_src.h
 };
 SDL_RenderCopy(renderer, old_scene, &old_src, &old_dst);
 if (dx || dy) SDL_RenderCopy(renderer, new_scene, &new_src, &new_dst);
 SDL_RenderSetClipRect(renderer, NULL);
}
/* Compose 1D coverage using runs of equal alpha; no CPU texture readback. */
void bg_transition_mask_frame(int horizontal, int pillars_alpha, const uint8_t *coverage) {
 clear_transition_output();
 SDL_RenderCopy(renderer, old_scene, NULL, NULL);
 SDL_Rect center = {0, 0, 960, 544};
 if (pillars_alpha >= 0) {
  draw_transition_border((Uint8)pillars_alpha, 0);
  center = center_playfield;
 }
 int first = horizontal ? center.x : center.y;
 int end = first + (horizontal ? center.w : center.h);
 for (int i = first, j; i < end; i = j) {
  for (j = i + 1; j < end && coverage[j] == coverage[i]; ++j) {}
  SDL_Rect strip = horizontal ? (SDL_Rect){i, center.y, j-i, center.h}
                              : (SDL_Rect){center.x, i, center.w, j-i};
  copy_alpha_rect(&strip, coverage[i]);
 }
 SDL_SetTextureAlphaMod(new_scene, 255);
}
void bg_transition_end(void){SDL_SetRenderTarget(renderer,NULL);}
int bg_image_size(const char *path,int *w,int *h){
 char key[2048];snprintf(key,sizeof(key),"%d:%d:%d:%d:%d:%d:%s",mono_r,mono_g,mono_b,ambient_r,ambient_g,ambient_b,path);
 for(int i=0;i<64;i++)if(pictures[i].texture&&!strcmp(pictures[i].key,key)){
  *w=pictures[i].w;*h=pictures[i].h;return 0;
 }
 SDL_Surface *s=asset_image(path);if(!s){error(path,IMG_GetError());return -1;}
 *w=s->w;*h=s->h;SDL_FreeSurface(s);return 0;
}
void bg_filter(int r,int g,int b,int ar,int ag,int ab){mono_r=r;mono_g=g;mono_b=b;ambient_r=ar;ambient_g=ag;ambient_b=ab;}void bg_shake_frame(int x,int y){SDL_SetRenderTarget(renderer,NULL);SDL_SetRenderDrawColor(renderer,0,0,0,255);SDL_RenderClear(renderer);SDL_Rect dst={x,y,960,544};SDL_RenderCopy(renderer,new_scene,NULL,&dst);}
#ifdef BG_TEST_INPUT
/* Inspect the actual SDL target, not the logical stage or transition metadata. */
int bg_test_classify_touch_delta(int dx,int dy){return touch_swipe_right(dx,dy);}
int bg_test_touch_sample(int pressed,int id,int tx,int ty,int *x,int *y){
 static BgTouchState state;
 return touch_sample(&state,pressed,id,tx,ty,x,y);
}
int bg_test_transition_rgb(int incoming, int x, int y, unsigned char *rgb) {
 SDL_Texture *target = incoming < 0 ? NULL : (incoming ? new_scene : old_scene);
 if (incoming >= 0 && !target) return -1;
 SDL_Texture *previous = SDL_GetRenderTarget(renderer);
 if (SDL_SetRenderTarget(renderer, target) < 0) return -1;
 SDL_Rect pixel = {x, y, 1, 1};
 unsigned char rgba[4];
 int status = SDL_RenderReadPixels(renderer, &pixel, SDL_PIXELFORMAT_RGBA32, rgba, sizeof(rgba));
 if (SDL_SetRenderTarget(renderer, previous) < 0 || status < 0) return -1;
 memcpy(rgb, rgba, 3);
 return 0;
}
#endif
#ifdef BG_TEST_INPUT
void bg_inject_hover(int x,int y){
 SDL_Event e;SDL_zero(e);e.type=SDL_MOUSEMOTION;e.motion.x=x;e.motion.y=y;SDL_PushEvent(&e);
}
void bg_inject_tap(int x,int y){
 SDL_Event e;SDL_zero(e);e.type=SDL_MOUSEBUTTONDOWN;e.button.button=SDL_BUTTON_LEFT;e.button.x=x;e.button.y=y;SDL_PushEvent(&e);
}
void bg_inject_event(int kind,int code,int repeat){
 SDL_Event e;SDL_zero(e);
 if(kind==3){e.type=SDL_USEREVENT;e.user.code=code;SDL_PushEvent(&e);return;}
 if(kind==0){SDL_Keycode keys[]={0,SDLK_UP,SDLK_DOWN,SDLK_LEFT,SDLK_RIGHT,SDLK_RETURN,SDLK_ESCAPE,SDLK_TAB,SDLK_q,SDLK_e,SDLK_a,SDLK_s,SDLK_h};e.type=SDL_KEYDOWN;e.key.keysym.sym=keys[code];e.key.repeat=repeat;}
 else if(kind==1){int buttons[]={SDL_CONTROLLER_BUTTON_A,SDL_CONTROLLER_BUTTON_B,SDL_CONTROLLER_BUTTON_X,SDL_CONTROLLER_BUTTON_Y,SDL_CONTROLLER_BUTTON_BACK,SDL_CONTROLLER_BUTTON_GUIDE,SDL_CONTROLLER_BUTTON_START,SDL_CONTROLLER_BUTTON_DPAD_UP,SDL_CONTROLLER_BUTTON_DPAD_DOWN,SDL_CONTROLLER_BUTTON_DPAD_LEFT,SDL_CONTROLLER_BUTTON_DPAD_RIGHT};e.type=SDL_CONTROLLERBUTTONDOWN;e.cbutton.button=buttons[code];}
 else{e.type=SDL_WINDOWEVENT;e.window.event=code?SDL_WINDOWEVENT_FOCUS_GAINED:SDL_WINDOWEVENT_FOCUS_LOST;}
 SDL_PushEvent(&e);
}
#endif

#ifdef BG_TEST_INPUT
int bg_test_channel_playing(int channel){return Mix_Playing(channel);}
#endif

#ifdef BG_TEST_INPUT
int bg_test_music_fading(void){return Mix_FadingMusic();}
int bg_test_ambient_fading(void){return Mix_FadingChannel(0);}
#endif

#ifdef BG_TEST_INPUT
void bg_test_halt_channel(int channel){Mix_HaltChannel(channel);}
unsigned int bg_test_ambient_prefix(void){unsigned int h=2166136261u;if(ambient)for(size_t i=0;i<ambient->alen&&i<4096;i++)h=(h^ambient->abuf[i])*16777619u;return h;}
int bg_test_music_paused(void){return Mix_PausedMusic();}
int bg_test_music_volume(void){return Mix_VolumeMusic(-1);}
int bg_test_channel_volume(int channel){return Mix_Volume(channel,-1);}
#endif
