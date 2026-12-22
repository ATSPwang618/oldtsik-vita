/* Host sanitizer coverage of real libpng/FreeType and our stream callbacks.
 * Only the original test fixtures are read. No game data or GPU emulation. */
#include "../native/platform/assets/codec.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct {uint8_t *bytes;size_t size,calls,fail_at;} Source;
static uint8_t *load(const char *path,size_t *size){
 FILE *f=fopen(path,"rb");assert(f);assert(!fseek(f,0,SEEK_END));long n=ftell(f);assert(n>0);rewind(f);
 uint8_t *b=malloc((size_t)n);assert(b);assert(fread(b,1,(size_t)n,f)==(size_t)n);fclose(f);*size=(size_t)n;return b;
}
static size_t read_source(void *ctx,uint64_t offset,uint8_t *out,size_t count){
 Source *s=ctx;s->calls++;if(s->calls==s->fail_at)return 0;
 assert(offset<=s->size&&count<=s->size-offset);memcpy(out,s->bytes+(size_t)offset,count);return count;
}
int main(void){
 size_t png_len=0;uint8_t *png=load("native/tests/fixtures/native-pixel.png",&png_len),rgba[16],error[192];uint32_t w=0,h=0;
 assert(!ngcodec_png_info(png,png_len,&w,&h,(char *)error,sizeof(error)));assert(w==2&&h==2);
 assert(!ngcodec_png_decode(png,png_len,rgba,sizeof(rgba),(char *)error,sizeof(error)));assert(rgba[0]==255&&rgba[7]==128);
 assert(ngcodec_png_decode(png,png_len,rgba,sizeof(rgba)-1,(char *)error,sizeof(error))<0);
 size_t encoded_len=0;assert(!ngcodec_png_encode(2,2,rgba,sizeof(rgba),NULL,&encoded_len,(char *)error,sizeof(error)));assert(encoded_len&&encoded_len<4096);
 uint8_t *encoded=malloc(encoded_len);assert(encoded);size_t short_len=1;assert(ngcodec_png_encode(2,2,rgba,sizeof(rgba),encoded,&short_len,(char *)error,sizeof(error))<0);
 assert(!ngcodec_png_encode(2,2,rgba,sizeof(rgba),encoded,&encoded_len,(char *)error,sizeof(error)));uint8_t roundtrip[16];assert(!ngcodec_png_decode(encoded,encoded_len,roundtrip,sizeof(roundtrip),(char *)error,sizeof(error)));assert(!memcmp(rgba,roundtrip,sizeof(rgba)));free(encoded);
 assert(ngcodec_png_encode(0,2,rgba,sizeof(rgba),NULL,&encoded_len,(char *)error,sizeof(error))<0);

 for(size_t cut=0;cut<png_len;cut++)(void)ngcodec_png_decode(png,cut,rgba,sizeof(rgba),(char *)error,sizeof(error));
 free(png);
 Source src={0};src.bytes=load("native/tests/fixtures/native-geometry.ttf",&src.size);
 size_t open_calls=0;
 for(unsigned round=0;round<60;round++){
  src.calls=0;src.fail_at=0;
  NgFont *font=ngfont_open(&src,src.size,read_source,(char *)error,sizeof(error));assert(font);open_calls=src.calls;
  NgFontMetrics m;assert(!ngfont_metrics(font,24,&m));assert(m.ascent>0&&m.descent<0);
  assert(ngfont_has(font,0x6708));assert(!ngfont_has(font,0x59ec));
  for(unsigned i=0;i<3;i++)for(unsigned outline=0;outline<=2;outline++){
   NgGlyph g={0};uint32_t chars[]={0x6708,0x59ec,' '};assert(!ngfont_raster(font,18+i*13,chars[i],outline,&g));
   assert(g.width>=0&&g.height>=0&&g.length==(size_t)g.width*g.height);assert(!g.length||g.alpha);
   ngfont_glyph_free(&g);assert(!g.alpha&&!g.length);
  }
  ngfont_close(font);
 }
 for(size_t failure=1;failure<=open_calls;failure++){
  src.calls=0;src.fail_at=failure;
  NgFont *font=ngfont_open(&src,src.size,read_source,(char *)error,sizeof(error));if(font)ngfont_close(font);
 }
 src.fail_at=0;assert(!ngfont_open(&src,16,read_source,(char *)error,sizeof(error)));
 free(src.bytes);puts("Real libpng/FreeType lifecycle, outline/.notdef, truncated input and callback failures: PASS (host ASan/UBSan)");return 0;
}
