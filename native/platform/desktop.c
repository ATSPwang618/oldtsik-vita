/* Desktop SDL compatibility only; Vita uses platform/system. */
#include <SDL.h>
int bg_movie_draw(SDL_Renderer *renderer,int kind){(void)renderer;(void)kind;return 0;}
void bg_movie_stop(void){}
void bg_native_lifecycle_init(void){}
void bg_native_lifecycle_quit(void){}
int bg_native_lifecycle_poll(void){return 0;}
void bg_native_clocks_apply(const char *reason){(void)reason;}
