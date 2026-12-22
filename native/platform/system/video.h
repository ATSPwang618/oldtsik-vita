#ifndef BG_NATIVE_VIDEO_H
#define BG_NATIVE_VIDEO_H
#include <stdint.h>
#include <stddef.h>
typedef struct NgVideo NgVideo;
typedef struct {const uint8_t *data;uint32_t width,height;size_t bytes;uint64_t timestamp;} NgVideoFrame;
NgVideo *ngvideo_open(int kind,char *error,size_t capacity);
int ngvideo_close(NgVideo *player);
void ngvideo_release(NgVideo *player);
int ngvideo_next(NgVideo *player,NgVideoFrame *out);
const char *ngvideo_error(NgVideo *player);
#endif
