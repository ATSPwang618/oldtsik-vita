/* Standalone libpng; input/output bounds checked before caller allocation. */
#include "codec.h"
#include <png.h>
#include <string.h>
#include <stdio.h>
static int fail(char *error,size_t capacity,const char *message){if(error&&capacity)snprintf(error,capacity,"%.180s",message);return -1;}
static int begin(png_image *image,const uint8_t *input,size_t length,char *error,size_t capacity){
 if(!input||length<33||length>NGCODEC_MAX_PNG_BYTES)return fail(error,capacity,"Invalid PNG input length");
 memset(image,0,sizeof(*image));image->version=PNG_IMAGE_VERSION;
 if(!png_image_begin_read_from_memory(image,input,length)){
  fail(error,capacity,image->message);png_image_free(image);return -1;
 }
 uint64_t pixels=(uint64_t)image->width*image->height;
 if(!image->width||!image->height||image->width>NGCODEC_MAX_DIMENSION||image->height>NGCODEC_MAX_DIMENSION||pixels>NGCODEC_MAX_RGBA_BYTES/4u){
  png_image_free(image);return fail(error,capacity,"PNG dimensions/output exceed budget");
 }
 image->format=PNG_FORMAT_RGBA;return 0;
}
int ngcodec_png_info(const uint8_t *input,size_t length,uint32_t *width,uint32_t *height,char *error,size_t capacity){
 if(!width||!height)return fail(error,capacity,"PNG dimensions pointers missing");
 png_image image;if(begin(&image,input,length,error,capacity)<0)return -1;
 *width=image.width;*height=image.height;png_image_free(&image);return 0;
}
int ngcodec_png_decode(const uint8_t *input,size_t length,uint8_t *out,size_t out_length,char *error,size_t capacity){
 png_image image;if(begin(&image,input,length,error,capacity)<0)return -1;
 if(!out||out_length!=(size_t)image.width*image.height*4u){png_image_free(&image);return fail(error,capacity,"RGBA output length mismatch");}
 if(!png_image_finish_read(&image,NULL,out,0,NULL)){
  fail(error,capacity,image.message);png_image_free(&image);return -1;
 }
 png_image_free(&image);return 0;
}

/* Two-pass bounded memory encoder; no filenames, filesystem or save access. */
int ngcodec_png_encode(uint32_t width,uint32_t height,const uint8_t *rgba,size_t bytes,uint8_t *output,size_t *length,char *error,size_t capacity){
 if(!rgba||!length||!width||!height||width>NGCODEC_MAX_DIMENSION||height>NGCODEC_MAX_DIMENSION||
    (uint64_t)width*height*4u>NGCODEC_MAX_RGBA_BYTES||bytes!=(size_t)width*height*4u)return fail(error,capacity,"Invalid RGBA PNG encode buffer");
 png_image image;memset(&image,0,sizeof(image));image.version=PNG_IMAGE_VERSION;image.width=width;image.height=height;image.format=PNG_FORMAT_RGBA;
 png_alloc_size_t size=output?*length:0;
 if(!png_image_write_to_memory(&image,output,&size,0,rgba,0,NULL)){
  fail(error,capacity,image.message);png_image_free(&image);return -1;
 }
 if(size>NGCODEC_MAX_RGBA_BYTES+65536u){png_image_free(&image);return fail(error,capacity,"PNG encoded output exceeds budget");}
 *length=(size_t)size;png_image_free(&image);return 0;
}
