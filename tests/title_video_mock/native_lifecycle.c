/* Native lifecycle tests; callbacks are dispatched only by the UI-thread poll.
 * Does not establish firmware notification timing or hardware suspend behavior. */
#define __vita__ 1
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "lifecycle_sdk.h"
static SceKernelCallbackFunction callback;
static unsigned pending;
static int overlay,required,appstate_error,create_error,register_error,deleted,unregistered;
SceUID sceKernelCreateCallback(const char *n,unsigned a,SceKernelCallbackFunction f,void *u) {
    (void)n;assert(!a && !u);callback=f;return create_error?-1:42;
}
int sceKernelDeleteCallback(SceUID id) { assert(id==42);deleted++;return 0; }
int sceKernelCheckCallback(void) { if(pending){unsigned f=pending;pending=0;callback(1,1,(int)f,NULL);}return 0; }
int scePowerRegisterCallback(SceUID id) { assert(id==42);return register_error?-1:0; }
int scePowerUnregisterCallback(SceUID id) { assert(id==42);unregistered++;return 0; }
int scePowerIsSuspendRequired(void) { return required; }
int _sceAppMgrGetAppState(SceAppMgrAppState *s,unsigned n,unsigned v) {
    assert(n==sizeof(*s) && v==0);s->isSystemUiOverlaid=overlay;return appstate_error?-1:0;
}
#include "../../native/platform/lifecycle.c"
int main(void) {
    bg_native_lifecycle_init();assert(!bg_native_lifecycle_poll());
    overlay=1;assert(bg_native_lifecycle_poll()==15);assert(!bg_native_lifecycle_poll());
    overlay=0;assert(bg_native_lifecycle_poll()==16);assert(!bg_native_lifecycle_poll());
    required=1;assert(bg_native_lifecycle_poll()==15);assert(!bg_native_lifecycle_poll());
    required=0;pending=SCE_POWER_CB_SYSTEM_RESUME;assert(bg_native_lifecycle_poll()==16);assert(!bg_native_lifecycle_poll());
    /* If OS froze us before suspend could be polled, synthesize a stop/resume
     * pair on wake. No old decode frame may survive into resumed title draw. */
    pending=SCE_POWER_CB_APP_RESUME;assert(bg_native_lifecycle_poll()==15);
    assert(bg_native_lifecycle_poll()==16);assert(!bg_native_lifecycle_poll());
    pending=SCE_POWER_CB_APP_SUSPEND;assert(bg_native_lifecycle_poll()==15);
    assert(!bg_native_lifecycle_poll());pending=SCE_POWER_CB_APP_RESUME;
    assert(bg_native_lifecycle_poll()==16);
    overlay=1;pending=SCE_POWER_CB_SYSTEM_RESUME;assert(bg_native_lifecycle_poll()==15);
    assert(!bg_native_lifecycle_poll());overlay=0;assert(bg_native_lifecycle_poll()==16);
    /* Failed app-state API cannot create a false overlay from invalid data. */
    appstate_error=1;overlay=1;assert(!bg_native_lifecycle_poll());
    pending=SCE_POWER_CB_SYSTEM_RESUME;assert(bg_native_lifecycle_poll()==15);
    assert(bg_native_lifecycle_poll()==16);
    bg_native_lifecycle_quit();assert(deleted==1 && unregistered==1);
    bg_native_lifecycle_quit();assert(deleted==1);
    register_error=1;bg_native_lifecycle_init();bg_native_lifecycle_quit();assert(deleted==2 && unregistered==1);
    create_error=1;bg_native_lifecycle_init();bg_native_lifecycle_quit();assert(deleted==2);
    puts("Vita native lifecycle notification/overlay polling: PASS (not device validation)");return 0;
}
