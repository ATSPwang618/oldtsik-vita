/* Host failpoint tests compile production native system against actual VitaSDK
 * declarations. These are not Vita input/hardware/suspend acceptance. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <psp2/ctrl.h>
#include <psp2/touch.h>
#include <psp2/power.h>
#include <psp2/appmgr.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/kernel/threadmgr.h>
#include "../native/platform/system/runtime.c"
static int calls,fail_at,pad_reads,touch_reads,callbacks,registered;
static int mode,touch_mode,overlay,suspend_required,pending_flags,read_zero;
static int fail_unregister,fail_delete;
static int bad_clocks,clock_sets,delays;static SceUInt last_delay;
static SceKernelCallbackFunction callback;static void *callback_user;
static SceUInt64 process_time=123456789;
static int step(void){return ++calls==fail_at?-19:0;}
int sceCtrlGetSamplingMode(SceCtrlPadInputMode *out){if(step()<0)return -19;*out=(SceCtrlPadInputMode)mode;return mode;}
int sceCtrlSetSamplingMode(SceCtrlPadInputMode value){if(step()<0)return -19;int old=mode;mode=value;return old;}
int sceTouchGetSamplingState(SceUInt32 port,SceTouchSamplingState *out){assert(port==0);if(step()<0)return -19;*out=(SceTouchSamplingState)touch_mode;return 0;}
int sceTouchSetSamplingState(SceUInt32 port,SceTouchSamplingState value){assert(port==0);if(step()<0)return -19;touch_mode=value;return 0;}
int sceKernelCreateCallback(const char *name,unsigned attr,SceKernelCallbackFunction func,void *user){assert(name&&!attr&&func&&user);if(step()<0)return -19;callbacks++;callback=func;callback_user=user;return 23;}
int sceKernelDeleteCallback(SceUID id){assert(id==23&&callbacks==1&&!registered);if(fail_delete)return -33;callbacks--;callback=NULL;callback_user=NULL;return 0;}
int scePowerRegisterCallback(SceUID id){assert(id==23&&callbacks==1&&!registered);if(step()<0)return -19;registered=1;return 0;}
int scePowerUnregisterCallback(SceUID id){assert(id==23&&registered);if(fail_unregister)return -34;registered=0;return 0;}
int sceKernelCheckCallback(void){if(step()<0)return -19;if(pending_flags){int flags=pending_flags;pending_flags=0;assert(callback);callback(23,1,flags,callback_user);}return 0;}
int _sceAppMgrGetAppState(SceAppMgrAppState *state,SceSize size,SceUInt32 version){assert(size==sizeof(*state)&&version==0);state->isSystemUiOverlaid=overlay;return 0;}
SceBool scePowerIsSuspendRequired(void){return suspend_required;}
int sceCtrlPeekBufferPositive(int port,SceCtrlData *out,int count){assert(port==0&&count==1);pad_reads++;if(step()<0)return -19;memset(out,0,sizeof(*out));out->buttons=SCE_CTRL_CROSS;out->lx=63;out->ly=193;return read_zero?0:1;}
int sceTouchPeek(SceUInt32 port,SceTouchData *out,SceUInt32 count){assert(port==0&&count==1);touch_reads++;if(step()<0)return -19;memset(out,0,sizeof(*out));out->reportNum=1;out->report[0].id=7;out->report[0].x=1918;out->report[0].y=1086;return read_zero?0:1;}
SceUInt64 sceKernelGetProcessTimeWide(void){return process_time;}
int sceKernelDelayThreadCB(SceUInt delay){delays++;last_delay=delay;return step();}
int scePowerSetArmClockFrequency(int v){assert(v==444);clock_sets++;return bad_clocks?-7:0;}
int scePowerSetGpuClockFrequency(int v){assert(v==222);clock_sets++;return 0;}
int scePowerSetBusClockFrequency(int v){assert(v==222);clock_sets++;return 0;}
int scePowerSetGpuXbarClockFrequency(int v){assert(v==111);clock_sets++;return 0;}
int scePowerGetArmClockFrequency(void){return bad_clocks?333:444;}
int scePowerGetGpuClockFrequency(void){return 222;}
int scePowerGetBusClockFrequency(void){return 222;}
int scePowerGetGpuXbarClockFrequency(void){return 111;}
static void balanced(void){assert(!callbacks&&!registered&&!mode&&!touch_mode);}
int main(void){
 char error[192]={0};NgRawSample raw;NgClockReport clocks;
 assert(!ngsys_open(NULL,0));balanced();
 calls=0;NgSystem *s=ngsys_open(error,sizeof(error));assert(s);int open_calls=calls;
 assert(!ngsys_open(error,sizeof(error)));assert(strstr(error,"already"));
 assert(ngsys_sample(s,&raw)==1&&raw.buttons==SCE_CTRL_CROSS&&raw.lx==63&&raw.ly==193&&raw.touch_count==1&&raw.touch_x==1918&&raw.touch_y==1086&&raw.now_ms==123456);
 assert(ngsys_ticks(s)==123456);process_time=((SceUInt64)0x100000000ULL+77)*1000;assert(ngsys_ticks(s)==77);
 int reads=pad_reads;overlay=1;assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==15&&pad_reads==reads);
 assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==0&&raw.buttons==0&&pad_reads==reads);
 overlay=0;assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==16&&pad_reads==reads);
 assert(ngsys_sample(s,&raw)==1&&pad_reads==reads+1);
 pending_flags=SCE_POWER_CB_SYSTEM_RESUME;
 assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==15);assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==16);
 pending_flags=SCE_POWER_CB_APP_SUSPEND;assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==15);
 pending_flags=SCE_POWER_CB_APP_RESUME;assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==16);
 ngsys_clocks(&clocks);assert(clock_sets==4&&clocks.rc[0]==0&&clocks.actual[3]==111);
 bad_clocks=1;ngsys_clocks(&clocks);assert(clock_sets==8&&clocks.rc[0]==-7&&clocks.actual[0]==333);bad_clocks=0;
 assert(ngsys_delay(s,0)==0&&delays==0);assert(ngsys_delay(s,17)==0&&last_delay==17000);
 assert(ngsys_delay(s,2500)==0&&delays==4&&last_delay==500000);
 fail_at=calls+1;assert(ngsys_delay(s,1)<0);fail_at=0;
 read_zero=1;assert(ngsys_sample(s,&raw)==0);read_zero=0;
 for(int offset=1;offset<=3;offset++){fail_at=calls+offset;assert(ngsys_sample(s,&raw)<0);fail_at=0;}
 fail_unregister=1;assert(ngsys_close(s)<0);assert(callbacks==1&&registered&&owner==s);
 pending_flags=SCE_POWER_CB_SYSTEM_SUSPEND;assert(ngsys_sample(s,&raw)==1&&raw.lifecycle==15);
 fail_unregister=0;fail_delete=1;assert(ngsys_close(s)<0);assert(callbacks==1&&!registered&&owner==s);
 fail_delete=0;assert(ngsys_close(s)==0);balanced();
 for(int failure=1;failure<=open_calls;failure++){
  calls=0;fail_at=failure;s=ngsys_open(error,sizeof(error));assert(!s);balanced();assert(error[0]);
 }
 fail_at=0;s=ngsys_open(error,sizeof(error));assert(s);assert(ngsys_close(s)==0);balanced();
 mode=SCE_CTRL_MODE_ANALOG_WIDE;touch_mode=SCE_TOUCH_SAMPLING_STATE_START;
 s=ngsys_open(error,sizeof(error));assert(s&&mode==SCE_CTRL_MODE_ANALOG);
 assert(ngsys_close(s)==0&&mode==SCE_CTRL_MODE_ANALOG_WIDE&&touch_mode==SCE_TOUCH_SAMPLING_STATE_START&&!callbacks&&!registered);
 mode=touch_mode=0;balanced();
 assert(ngsys_sample(NULL,&raw)<0);assert(ngsys_delay(NULL,1)<0);assert(ngsys_close(NULL)==0);
 puts("Native system actual-SDK ABI: init failpoints, owned sampling/callback cleanup, lifecycle ordering, clock report, raw input/timing PASS (host mock, not device)");return 0;
}
