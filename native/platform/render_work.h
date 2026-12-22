#ifndef BG_RENDER_WORK_H
#define BG_RENDER_WORK_H
#include <stdint.h>
typedef struct {
 uint64_t font_reads,font_read_bytes,font_opens,cmap_checks,measure_calls,metric_calls;
 uint64_t rasterizations,text_draws,image_loads,ui_passes,ui_copies;
} BgRenderWork;
#endif
