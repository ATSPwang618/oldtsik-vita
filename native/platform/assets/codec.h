#ifndef BG_NATIVE_CODEC_H
#define BG_NATIVE_CODEC_H
#include <stdint.h>
#include <stddef.h>
#define NGCODEC_MAX_PNG_BYTES (16u*1024u*1024u)
#define NGCODEC_MAX_RGBA_BYTES (32u*1024u*1024u)
#define NGCODEC_MAX_DIMENSION 4096u
int ngcodec_png_info(const uint8_t *input,size_t length,uint32_t *width,uint32_t *height,char *error,size_t capacity);
int ngcodec_png_decode(const uint8_t *input,size_t length,uint8_t *out,size_t out_length,char *error,size_t capacity);
int ngcodec_png_encode(uint32_t width,uint32_t height,const uint8_t *rgba,size_t bytes,uint8_t *output,size_t *length,char *error,size_t capacity);
typedef size_t (*NgFontRead)(void *context,uint64_t offset,uint8_t *buffer,size_t count);
typedef struct NgFont NgFont;
typedef struct {int32_t ascent,descent,height;} NgFontMetrics;
typedef struct {int32_t width,height,left,top,advance;uint8_t *alpha;size_t length;} NgGlyph;
NgFont *ngfont_open(void *context,uint64_t length,NgFontRead read,char *error,size_t capacity);
void ngfont_close(NgFont *font);
int ngfont_has(NgFont *font,uint32_t codepoint);
int ngfont_kerning(NgFont *font,uint32_t size,uint32_t left,uint32_t right);
int ngfont_metrics(NgFont *font,uint32_t size,NgFontMetrics *out);
int ngfont_raster(NgFont *font,uint32_t size,uint32_t codepoint,uint32_t outline,NgGlyph *out);
void ngfont_glyph_free(NgGlyph *glyph);
const char *ngfont_error(NgFont *font);
const char *ngfont_family(NgFont *font);
#endif
