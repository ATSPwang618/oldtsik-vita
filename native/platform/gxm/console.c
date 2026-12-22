/* No SDL log callback: the Rust bounded console worker uses this raw sink. */
#include <psp2/kernel/clib.h>
int bg_console_emit(const char *line){return sceClibPrintf("%s",line);}
