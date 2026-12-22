/* Independent FreeType; Rust owns the bounded source cursor until close. */
#include "codec.h"
#include <ft2build.h>
#include FT_FREETYPE_H
#include FT_GLYPH_H
#include FT_STROKER_H
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
struct NgFont {FT_Library library;FT_Face face;FT_StreamRec stream;NgFontRead read;void *context;char error[192];};
static int fail(NgFont *f,const char *stage,int code){snprintf(f->error,sizeof(f->error),"%.150s: %d",stage,code);return -1;}
static unsigned long read_font(FT_Stream stream,unsigned long offset,unsigned char *buffer,unsigned long count){
 NgFont *f=stream->descriptor.pointer;
 if(offset>stream->size)return count?0:1;
 if(!count)return 0;
 if(count>stream->size-offset)count=stream->size-offset;
 return (unsigned long)f->read(f->context,offset,buffer,(size_t)count);
}
static void close_stream(FT_Stream s){(void)s;}
const char *ngfont_family(NgFont *f){return f&&f->face&&f->face->family_name?f->face->family_name:"";}
const char *ngfont_error(NgFont *f){return f?f->error:"Font not open";}
void ngfont_close(NgFont *f){if(!f)return;if(f->face)FT_Done_Face(f->face);if(f->library)FT_Done_FreeType(f->library);free(f);}
NgFont *ngfont_open(void *context,uint64_t length,NgFontRead read,char *error,size_t capacity){
 if(!context||!read||!length||length>64u*1024u*1024u||length>ULONG_MAX){if(error&&capacity)snprintf(error,capacity,"Invalid font source length/callback");return NULL;}
 NgFont *f=calloc(1,sizeof(*f));if(!f)return NULL;
 f->context=context;f->read=read;
 int rc=FT_Init_FreeType(&f->library);
 if(rc){fail(f,"FreeType init",rc);goto bad;}
 f->stream.size=(unsigned long)length;f->stream.descriptor.pointer=f;f->stream.read=read_font;f->stream.close=close_stream;
 FT_Open_Args args={0};args.flags=FT_OPEN_STREAM;args.stream=&f->stream;
 rc=FT_Open_Face(f->library,&args,0,&f->face);
 if(rc){fail(f,"FreeType face",rc);goto bad;}
 rc=FT_Select_Charmap(f->face,FT_ENCODING_UNICODE);
 if(rc){fail(f,"Unicode cmap",rc);goto bad;}
 return f;
 bad:if(error&&capacity)snprintf(error,capacity,"%s",f->error);ngfont_close(f);return NULL;
}
int ngfont_has(NgFont *f,uint32_t cp){return f&&cp<=0x10ffff&&!(cp>=0xd800&&cp<=0xdfff)&&FT_Get_Char_Index(f->face,cp)!=0;}
static int set_size(NgFont *f,uint32_t size){
 if(!f||size<8||size>96)return f?fail(f,"Font size out of range",-1):-1;
 int rc=FT_Set_Char_Size(f->face,0,(FT_F26Dot6)size*64,0,0);return rc?fail(f,"Set font size",rc):0;
}
int ngfont_kerning(NgFont *f,uint32_t size,uint32_t left,uint32_t right){
 if(set_size(f,size)<0||!FT_HAS_KERNING(f->face))return 0;
 FT_Vector delta={0};if(FT_Get_Kerning(f->face,FT_Get_Char_Index(f->face,left),FT_Get_Char_Index(f->face,right),FT_KERNING_DEFAULT,&delta))return 0;
 return (int)(delta.x/64);
}
int ngfont_metrics(NgFont *f,uint32_t size,NgFontMetrics *out){
 if(!out||set_size(f,size)<0)return -1;
 out->ascent=(int32_t)((f->face->size->metrics.ascender+63)/64);
 out->descent=(int32_t)(f->face->size->metrics.descender/64);
 out->height=(int32_t)((f->face->size->metrics.height+63)/64);return 0;
}
void ngfont_glyph_free(NgGlyph *g){if(g){free(g->alpha);memset(g,0,sizeof(*g));}}
int ngfont_raster(NgFont *f,uint32_t size,uint32_t cp,uint32_t outline,NgGlyph *out){
 if(!out||!f)return -1;memset(out,0,sizeof(*out));
 if(outline>4||cp>0x10ffff||(cp>=0xd800&&cp<=0xdfff)||set_size(f,size)<0)return fail(f,"Invalid or missing glyph",-1);
 FT_UInt index=FT_Get_Char_Index(f->face,cp);
 int rc=FT_Load_Glyph(f->face,index,FT_LOAD_DEFAULT|FT_LOAD_TARGET_NORMAL);
 if(rc)return fail(f,"Load glyph",rc);
 int32_t advance=(int32_t)((f->face->glyph->advance.x+32)/64);
 FT_Glyph glyph=NULL;FT_Stroker stroker=NULL;
 rc=FT_Get_Glyph(f->face->glyph,&glyph);if(rc)return fail(f,"Copy glyph",rc);
 if(outline&&glyph->format==FT_GLYPH_FORMAT_OUTLINE){
  rc=FT_Stroker_New(f->library,&stroker);if(rc)goto bad;
  FT_Stroker_Set(stroker,(FT_Fixed)outline*64,FT_STROKER_LINECAP_ROUND,FT_STROKER_LINEJOIN_ROUND,0);
  rc=FT_Glyph_Stroke(&glyph,stroker,1);if(rc)goto bad;
 }
 rc=FT_Glyph_To_Bitmap(&glyph,FT_RENDER_MODE_NORMAL,NULL,1);if(rc)goto bad;
 FT_BitmapGlyph bitmap=(FT_BitmapGlyph)glyph;FT_Bitmap *b=&bitmap->bitmap;
 if(b->width>512||b->rows>512||((uint64_t)b->width*b->rows)>512u*512u){rc=-1;goto bad;}
 if(b->width&&b->rows&&b->pixel_mode!=FT_PIXEL_MODE_GRAY&&b->pixel_mode!=FT_PIXEL_MODE_MONO){rc=-2;goto bad;}
 out->width=b->width;out->height=b->rows;out->left=bitmap->left;out->top=bitmap->top;out->advance=advance;
 out->length=(size_t)b->width*b->rows;
 if(out->length){
  out->alpha=malloc(out->length);if(!out->alpha){rc=-3;goto bad;}
  for(unsigned y=0;y<b->rows;y++){
   const unsigned char *row=b->pitch>=0?b->buffer+(size_t)y*b->pitch:b->buffer+(size_t)(b->rows-1-y)*(-b->pitch);
   for(unsigned x=0;x<b->width;x++)out->alpha[(size_t)y*b->width+x]=b->pixel_mode==FT_PIXEL_MODE_MONO?((row[x/8]&(0x80u>>(x%8)))?255:0):(uint8_t)(b->num_grays>1?(unsigned)row[x]*255u/(b->num_grays-1u):0);
  }
 }
 FT_Done_Glyph(glyph);if(stroker)FT_Stroker_Done(stroker);return 0;
 bad:if(glyph)FT_Done_Glyph(glyph);if(stroker)FT_Stroker_Done(stroker);ngfont_glyph_free(out);return fail(f,"Rasterize glyph",rc);
}
