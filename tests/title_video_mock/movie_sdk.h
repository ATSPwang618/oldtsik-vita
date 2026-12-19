#ifndef BG_TEST_MOVIE_SDK_H
#define BG_TEST_MOVIE_SDK_H
#include <stdint.h>
#include <stddef.h>
typedef int SceUID;
typedef int64_t SceOff;
typedef int SceAvPlayerHandle;
typedef struct {
    void *objectPointer;
    void *(*allocate)(void *, uint32_t, uint32_t);
    void (*deallocate)(void *, void *);
    void *(*allocateTexture)(void *, uint32_t, uint32_t);
    void (*deallocateTexture)(void *, void *);
} SceAvPlayerMemReplacement;
typedef struct {
    void *objectPointer;
    int (*open)(void *, const char *);
    int (*close)(void *);
    int (*readOffset)(void *, uint8_t *, uint64_t, uint32_t);
    uint64_t (*size)(void *);
} SceAvPlayerFileReplacement;
typedef struct { void *objectPointer; void (*eventCallback)(void *, int32_t, int32_t, void *); } SceAvPlayerEventReplacement;
typedef struct {
    SceAvPlayerMemReplacement memoryReplacement;
    SceAvPlayerFileReplacement fileReplacement;
    SceAvPlayerEventReplacement eventReplacement;
    int debugLevel; uint32_t basePriority; int numOutputVideoFrameBuffers;
    int autoStart; const char *defaultLanguage;
} SceAvPlayerInitData;
typedef union { struct { uint32_t width, height; float aspectRatio; uint32_t languageCode; } video; } SceAvPlayerStreamDetails;
typedef struct { uint8_t *pData; uint32_t reserved; uint64_t timeStamp; SceAvPlayerStreamDetails details; } SceAvPlayerFrameInfo;
typedef struct { uint32_t type, reserved; SceAvPlayerStreamDetails details; uint64_t duration, startTime; } SceAvPlayerStreamInfo;
#define SCE_AVPLAYER_VIDEO 0
#define SCE_SYSMODULE_AVPLAYER 1
#define SCE_SYSMODULE_ERROR_UNLOADED -2
#define SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW 1
#define SCE_GXM_MEMORY_ATTRIB_RW 3
#define SCE_O_RDONLY 0
#define SCE_SEEK_END 2
#define SCE_FALSE 0
#define SCE_TRUE 1
int sceGxmUnmapMemory(void *);
int sceKernelFreeMemBlock(SceUID);
SceUID sceKernelAllocMemBlock(const char *, int, uint32_t, void *);
int sceKernelGetMemBlockBase(SceUID, void **);
int sceGxmMapMemory(void *, uint32_t, int);
SceUID sceIoOpen(const char *, int, int);
SceOff sceIoLseek(SceUID, SceOff, int);
int sceIoClose(SceUID);
int sceIoPread(SceUID, void *, size_t, SceOff);
int sceSysmoduleIsLoaded(int);
int sceSysmoduleLoadModule(int);
int sceSysmoduleUnloadModule(int);
SceAvPlayerHandle sceAvPlayerInit(SceAvPlayerInitData *);
int sceAvPlayerClose(SceAvPlayerHandle);
int sceAvPlayerAddSource(SceAvPlayerHandle, const char *);
int sceAvPlayerGetStreamInfo(SceAvPlayerHandle, uint32_t, SceAvPlayerStreamInfo *);
int sceAvPlayerSetLooping(SceAvPlayerHandle, int);
int sceAvPlayerStart(SceAvPlayerHandle);
int sceAvPlayerGetVideoData(SceAvPlayerHandle, SceAvPlayerFrameInfo *);
#endif
