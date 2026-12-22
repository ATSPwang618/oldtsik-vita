/* SDL diagnostics to the bounded Rust worker. No network or filesystem I/O. */
#include <SDL.h>
static SDL_LogOutputFunction previous_output;
static void *previous_userdata;
static void (*writer)(int, int, const char *);
static int installed;
static void output(void *userdata, int category, SDL_LogPriority priority, const char *message) {
    (void)userdata;
    if (writer && priority >= SDL_LOG_PRIORITY_INFO) writer(category, (int)priority, message);
}
void bg_console_sdl_install(void (*callback)(int, int, const char *)) {
    if (installed || !callback) return;
    SDL_LogGetOutputFunction(&previous_output, &previous_userdata);
    writer = callback;
    SDL_LogSetOutputFunction(output, NULL);
    installed = 1;
}
void bg_console_sdl_restore(void) {
    if (!installed) return;
    SDL_LogSetOutputFunction(previous_output, previous_userdata);
    installed = 0;
    /* Keep writer valid for any callback already in flight during restoration. */
}
int bg_console_emit(const char *line) {
    (void)line;
    return -1;
}
