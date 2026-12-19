#ifndef BG_LIFECYCLE_TEST_SDK
#define BG_LIFECYCLE_TEST_SDK
#include <stdint.h>
typedef int SceUID;
typedef int (*SceKernelCallbackFunction)(int,int,int,void *);
typedef struct { uint32_t systemEventNum,appEventNum; int isSystemUiOverlaid; unsigned char reserved[116]; } SceAppMgrAppState;
#define SCE_POWER_CB_SYSTEM_SUSPEND 0x00010000u
#define SCE_POWER_CB_APP_SUSPEND 0x00400000u
#define SCE_POWER_CB_SYSTEM_RESUME 0x00040000u
#define SCE_POWER_CB_APP_RESUME 0x00200000u
#define SCE_TRUE 1
SceUID sceKernelCreateCallback(const char *,unsigned,SceKernelCallbackFunction,void *);
int sceKernelDeleteCallback(SceUID);
int sceKernelCheckCallback(void);
int scePowerRegisterCallback(SceUID);
int scePowerUnregisterCallback(SceUID);
int scePowerIsSuspendRequired(void);
int _sceAppMgrGetAppState(SceAppMgrAppState *,unsigned,unsigned);
#endif
