/* Direct VitaSDK system driver. No SDL, no input action mapping in C.
 * All APIs and callbacks belong to the UI thread. Callback only latches flags. */
#include "runtime.h"
#include <psp2/ctrl.h>
#include <psp2/touch.h>
#include <psp2/power.h>
#include <psp2/appmgr.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
unsigned int _newlib_heap_size_user = 192u*1024u*1024u;
struct NgSystem {
 SceCtrlPadInputMode old_pad;
 SceTouchSamplingState old_touch;
 int pad_changed,touch_changed,registered,blocked,reported,resume_boundary;
 SceUID callback;
 uint32_t flags;
 char error[192];
};
/* Sampling mode and front-touch settings are process-global. A second owner
 * would restore stale settings underneath the first; reject it explicitly. */
static NgSystem *owner;
_Static_assert(sizeof(NgRawSample)==36,"Rust raw input ABI");
_Static_assert(sizeof(NgClockReport)==32,"Rust clock ABI");
static int fail(NgSystem *s,const char *stage,int rc){snprintf(s->error,sizeof(s->error),"%.150s: %08x",stage,(unsigned)rc);return -1;}
const char *ngsys_error(NgSystem *s){return s?s->error:"Native system not open";}
static int power_event(int id,int count,int flags,void *data){
 (void)id;(void)count;NgSystem *s=data;s->flags|=(uint32_t)flags;return 0;
}
int ngsys_close(NgSystem *s){
 if(!s)return 0;
 if(s!=owner)return -1;
 /* Never free callback user data when unregister/delete has failed. Retain
  * this small context and exclusive lease rather than permit callback UAF. */
 if(s->registered){int rc=scePowerUnregisterCallback(s->callback);if(rc<0)return fail(s,"Unregister power callback; owner retained",rc);s->registered=0;}
 if(s->callback>=0){int rc=sceKernelDeleteCallback(s->callback);if(rc<0)return fail(s,"Delete power callback; owner retained",rc);s->callback=-1;}
 int result=0;
 if(s->touch_changed&&sceTouchSetSamplingState(SCE_TOUCH_PORT_FRONT,s->old_touch)<0)result=-1;
 if(s->pad_changed&&sceCtrlSetSamplingMode(s->old_pad)<0)result=-1;
 owner=NULL;free(s);return result;
}
NgSystem *ngsys_open(char *error,size_t capacity){
 if(!error||!capacity)return NULL;
 error[0]=0;
 if(owner){snprintf(error,capacity,"Native system already owned");return NULL;}
 NgSystem *s=calloc(1,sizeof(*s));if(!s){snprintf(error,capacity,"Allocate native system");return NULL;}
 s->callback=-1;owner=s;int rc;
 #define OPEN(call,stage) do {rc=(call);if(rc<0){fail(s,stage,rc);goto bad;}}while(0)
 OPEN(sceCtrlGetSamplingMode(&s->old_pad),"Read pad sampling mode");
 OPEN(sceTouchGetSamplingState(SCE_TOUCH_PORT_FRONT,&s->old_touch),"Read front touch sampling state");
 OPEN(sceCtrlSetSamplingMode(SCE_CTRL_MODE_ANALOG),"Enable analog sampling");s->pad_changed=1;
 OPEN(sceTouchSetSamplingState(SCE_TOUCH_PORT_FRONT,SCE_TOUCH_SAMPLING_STATE_START),"Enable front touch");s->touch_changed=1;
 OPEN(sceKernelCreateCallback("BG native system",0,power_event,s),"Create power callback");s->callback=rc;
 OPEN(scePowerRegisterCallback(s->callback),"Register power callback");s->registered=1;
 #undef OPEN
 return s;
 bad:snprintf(error,capacity,"%s",s->error);ngsys_close(s);return NULL;
}
uint32_t ngsys_ticks(NgSystem *s){(void)s;return (uint32_t)(sceKernelGetProcessTimeWide()/1000u);}
int ngsys_delay(NgSystem *s,uint32_t ms){
 if(!s||s!=owner)return -1;
 while(ms){uint32_t chunk=ms>1000?1000:ms;int rc=sceKernelDelayThreadCB(chunk*1000u);if(rc<0)return fail(s,"Callback-aware delay",rc);ms-=chunk;}
 return 0;
}
void ngsys_clocks(NgClockReport *out){
 if(!out)return;
 out->rc[0]=scePowerSetArmClockFrequency(444);
 out->rc[1]=scePowerSetGpuClockFrequency(222);
 out->rc[2]=scePowerSetBusClockFrequency(222);
 out->rc[3]=scePowerSetGpuXbarClockFrequency(111);
 out->actual[0]=scePowerGetArmClockFrequency();
 out->actual[1]=scePowerGetGpuClockFrequency();
 out->actual[2]=scePowerGetBusClockFrequency();
 out->actual[3]=scePowerGetGpuXbarClockFrequency();
}
int ngsys_sample(NgSystem *s,NgRawSample *out){
 if(!s||s!=owner||!out)return -1;
 memset(out,0,sizeof(*out));out->lx=out->ly=128;out->now_ms=ngsys_ticks(s);
 int rc=sceKernelCheckCallback();if(rc<0)return fail(s,"Dispatch power callbacks",rc);
 uint32_t flags=s->flags;s->flags=0;
 if(flags&(SCE_POWER_CB_SYSTEM_SUSPEND|SCE_POWER_CB_APP_SUSPEND))s->blocked=1;
 if(flags&(SCE_POWER_CB_SYSTEM_RESUME|SCE_POWER_CB_APP_RESUME)){s->blocked=0;s->resume_boundary=1;}
 SceAppMgrAppState state;memset(&state,0,sizeof(state));
 int overlaid=_sceAppMgrGetAppState(&state,sizeof(state),0)>=0&&state.isSystemUiOverlaid;
 int blocked=s->blocked||overlaid||scePowerIsSuspendRequired()==SCE_TRUE;
 if(s->resume_boundary){s->resume_boundary=0;if(!s->reported){s->reported=1;out->lifecycle=15;return 1;}}
 if(blocked!=s->reported){s->reported=blocked;out->lifecycle=blocked?15:16;return 1;}
 if(blocked)return 1; /* No controller/touch read while backgrounded. */
 SceCtrlData pad;memset(&pad,0,sizeof(pad));rc=sceCtrlPeekBufferPositive(0,&pad,1);
 if(rc<0)return fail(s,"Read native controller",rc);if(!rc)return 0;
 SceTouchData touch;memset(&touch,0,sizeof(touch));rc=sceTouchPeek(SCE_TOUCH_PORT_FRONT,&touch,1);
 if(rc<0)return fail(s,"Read native front touch",rc);if(!rc)return 0;
 if(touch.reportNum>SCE_TOUCH_MAX_REPORT)return fail(s,"Invalid native touch report count",-1);
 out->buttons=pad.buttons;out->lx=pad.lx;out->ly=pad.ly;out->touch_count=(int32_t)touch.reportNum;
 if(touch.reportNum){out->touch_id=touch.report[0].id;out->touch_x=touch.report[0].x;out->touch_y=touch.report[0].y;}
 return 1;
}
