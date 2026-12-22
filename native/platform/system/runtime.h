#ifndef BG_NATIVE_SYSTEM_H
#define BG_NATIVE_SYSTEM_H
#include <stddef.h>
#include <stdint.h>
typedef struct NgSystem NgSystem;
/* Fixed width ABI; never pass Vita SDK structs directly into Rust. */
typedef struct {
 uint32_t buttons;
 int32_t lx,ly,touch_count,touch_id,touch_x,touch_y,lifecycle;
 uint32_t now_ms;
} NgRawSample;
typedef struct {int32_t rc[4],actual[4];} NgClockReport;
NgSystem *ngsys_open(char *error,size_t capacity);
int ngsys_close(NgSystem *system);
int ngsys_sample(NgSystem *system,NgRawSample *out);
uint32_t ngsys_ticks(NgSystem *system);
int ngsys_delay(NgSystem *system,uint32_t ms);
void ngsys_clocks(NgClockReport *out);
const char *ngsys_error(NgSystem *system);
#endif
