/* SDL's Vita event pump does not emit background/suspend events. Bridge native
 * state into the existing 15/16 focus protocol BEFORE polling controls.
 * Created, checked and destroyed on the UI thread; callbacks only latch bits. */
#ifdef __vita__
#include <psp2/power.h>
#include <psp2/appmgr.h>
#include <psp2/kernel/threadmgr/callback.h>
#include <stdint.h>
#include <string.h>
static SceUID power_callback = -1;
static int registered, reported_suspended, native_suspended, resume_boundary;
static uint32_t power_flags;
static int power_event(int id, int count, int flags, void *data) {
    (void)id; (void)count; (void)data;
    power_flags |= (uint32_t)flags;
    return 0;
}
void bg_native_lifecycle_quit(void) {
    if (power_callback >= 0) {
        if (registered) scePowerUnregisterCallback(power_callback);
        sceKernelDeleteCallback(power_callback);
    }
    power_callback = -1; registered = 0;
    power_flags = 0; reported_suspended = native_suspended = resume_boundary = 0;
}
void bg_native_lifecycle_init(void) {
    bg_native_lifecycle_quit();
    power_callback = sceKernelCreateCallback("BG native lifecycle", 0, power_event, NULL);
    if (power_callback >= 0) {
        if (scePowerRegisterCallback(power_callback) >= 0) registered = 1;
        else { sceKernelDeleteCallback(power_callback); power_callback = -1; }
    }
}
int bg_native_lifecycle_poll(void) {
    /* CheckCallback dispatches callbacks of THIS owning UI thread. Never call
     * AvPlayer/SDL/GXM from power_event or a background callback thread. */
    sceKernelCheckCallback();
    uint32_t flags = power_flags; power_flags = 0;
    if (flags & (SCE_POWER_CB_SYSTEM_SUSPEND | SCE_POWER_CB_APP_SUSPEND)) native_suspended = 1;
    if (flags & (SCE_POWER_CB_SYSTEM_RESUME | SCE_POWER_CB_APP_RESUME)) {
        native_suspended = 0;
        resume_boundary = 1;
    }
    SceAppMgrAppState state;
    memset(&state, 0, sizeof(state));
    /* SDK exposes a version parameter without a published version contract.
     * Use baseline 0, and only consume the result on success. Power callbacks
     * and IsSuspendRequired remain the independent fallback if unavailable. */
    int overlaid = _sceAppMgrGetAppState(&state, sizeof(state), 0) >= 0 && state.isSystemUiOverlaid;
    int blocked = native_suspended || overlaid || scePowerIsSuspendRequired() == SCE_TRUE;
    if (resume_boundary) {
        resume_boundary = 0;
        /* Suspend can freeze the UI before it processes the pending notice.
         * On resume still deliver a stop tick first, then a fresh resume tick. */
        if (!reported_suspended) { reported_suspended = 1; return 15; }
    }
    if (blocked != reported_suspended) {
        reported_suspended = blocked;
        return blocked ? 15 : 16;
    }
    return 0;
}
#else
void bg_native_lifecycle_init(void) {}
void bg_native_lifecycle_quit(void) {}
int bg_native_lifecycle_poll(void) { return 0; }
#endif
