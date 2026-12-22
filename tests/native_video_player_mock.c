/* Production native AvPlayer owner, real VitaSDK declarations, host fake API.
 * No Sony decoder, firmware, or device playback is exercised. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <psp2/avplayer.h>
#include <psp2/gxm.h>
#include <psp2/sysmodule.h>
#include <psp2/kernel/sysmem.h>
#include <psp2/kernel/processmgr.h>
#include <psp2/io/fcntl.h>
#include "../native/platform/system/video.c"
static SceAvPlayerInitData saved;
static int calls,fail_at,loaded,players,files,blocks,mapped,poll_calls,start_calls,close_failure,ready_event=1,no_frames,unknown_frame,extra_audio;
static uint32_t mock_ticks;static void *gpu,*cpu,*allocation;static unsigned gpu_bytes;static int release_gpu_on_close=1;
static int step(void){return ++calls==fail_at?-19:0;}
int sceSysmoduleIsLoaded(SceSysmoduleModuleId id){assert(id==SCE_SYSMODULE_AVPLAYER);return loaded?0:(int)SCE_SYSMODULE_ERROR_UNLOADED;}
int sceSysmoduleLoadModule(SceSysmoduleModuleId id){assert(id==SCE_SYSMODULE_AVPLAYER&&!loaded);int rc=step();if(rc<0)return rc;loaded=1;return 0;}
int sceSysmoduleUnloadModule(SceSysmoduleModuleId id){assert(id==SCE_SYSMODULE_AVPLAYER&&loaded&&!players);loaded=0;return 0;}
SceUID sceKernelAllocMemBlock(const char*n,SceKernelMemBlockType type,SceSize size,SceKernelAllocMemBlockOpt *opt){assert(n&&type==SCE_KERNEL_MEMBLOCK_TYPE_USER_MAIN_PHYCONT_NC_RW&&!opt&&!allocation);if(step()<0)return -19;allocation=aligned_alloc(1024*1024,size);assert(allocation);gpu_bytes=size;blocks++;return 11;}
int sceKernelGetMemBlockBase(SceUID block,void **out){assert(block==11&&allocation);if(step()<0)return -19;*out=allocation;return 0;}
int sceKernelFreeMemBlock(SceUID block){assert(block==11&&allocation&&!mapped);free(allocation);allocation=NULL;blocks--;return 0;}
int sceGxmMapMemory(void *ptr,SceSize bytes,SceGxmMemoryAttribFlags attr){assert(ptr==allocation&&bytes==gpu_bytes&&attr==SCE_GXM_MEMORY_ATTRIB_RW);if(step()<0)return -19;mapped++;return 0;}
int sceGxmUnmapMemory(void *ptr){assert(ptr==allocation&&mapped==1);mapped--;return 0;}
SceUID sceIoOpen(const char*path,int flags,SceMode mode){assert(strstr(path,"app0:/thanks/title-")==path&&flags==SCE_O_RDONLY&&!mode);if(step()<0)return -19;files++;return 12;}
SceOff sceIoLseek(SceUID fd,SceOff offset,int mode){assert(fd==12&&!offset&&mode==SCE_SEEK_END);return 1024;}
int sceIoClose(SceUID fd){assert(fd==12&&files==1);files--;return 0;}
SceSSize sceIoPread(SceUID fd,void *buffer,SceSize size,SceOff offset){assert(fd==12&&buffer&&offset>=0&&(uint64_t)offset+size<=1024);memset(buffer,0,size);return size;}
SceUInt64 sceKernelGetProcessTimeWide(void){return (SceUInt64)mock_ticks*1000;}
SceAvPlayerHandle sceAvPlayerInit(SceAvPlayerInitData *init){if(step()<0)return 0;saved=*init;players++;assert(!init->autoStart&&init->numOutputVideoFrameBuffers==5);cpu=init->memoryReplacement.allocate(init->memoryReplacement.objectPointer,64,1024);gpu=init->memoryReplacement.allocateTexture(init->memoryReplacement.objectPointer,64,960*544*3/2);return ((SceAvPlayerHandle)0x80000123u);}
int sceAvPlayerAddSource(SceAvPlayerHandle h,const char *path){assert(h==((SceAvPlayerHandle)0x80000123u));if(step()<0)return -19;if(saved.fileReplacement.open(saved.fileReplacement.objectPointer,path)<0)return -1;if(ready_event)saved.eventReplacement.eventCallback(saved.eventReplacement.objectPointer,2,0,NULL);return 0;}
int sceAvPlayerStreamCount(SceAvPlayerHandle h){assert(h==((SceAvPlayerHandle)0x80000123u));if(step()<0)return -19;return extra_audio?2:1;}
int sceAvPlayerGetStreamInfo(SceAvPlayerHandle h,uint32_t id,SceAvPlayerStreamInfo *info){assert(h==((SceAvPlayerHandle)0x80000123u));if(step()<0)return -19;memset(info,0,sizeof(*info));info->type=id?SCE_AVPLAYER_AUDIO:SCE_AVPLAYER_VIDEO;info->details.video.width=960;info->details.video.height=544;return 0;}
int sceAvPlayerEnableStream(SceAvPlayerHandle h,uint32_t id){assert(h==((SceAvPlayerHandle)0x80000123u)&&id==0);return step();}
int sceAvPlayerSetLooping(SceAvPlayerHandle h,SceBool loop){assert(h==((SceAvPlayerHandle)0x80000123u)&&loop==SCE_TRUE);return step();}
int sceAvPlayerStart(SceAvPlayerHandle h){assert(h==((SceAvPlayerHandle)0x80000123u));start_calls++;mock_ticks+=50;return step();}
SceBool sceAvPlayerGetVideoData(SceAvPlayerHandle h,SceAvPlayerFrameInfo *out){assert(h==((SceAvPlayerHandle)0x80000123u));poll_calls++;if(no_frames)return SCE_FALSE;memset(out,0,sizeof(*out));out->pData=unknown_frame?(void*)64:gpu;out->details.video.width=960;out->details.video.height=544;out->timeStamp=mock_ticks;return SCE_TRUE;}
int sceAvPlayerClose(SceAvPlayerHandle h){assert(h==((SceAvPlayerHandle)0x80000123u)&&players==1);if(close_failure)return -23;players--;if(cpu)saved.memoryReplacement.deallocate(saved.memoryReplacement.objectPointer,cpu);if(gpu&&release_gpu_on_close)saved.memoryReplacement.deallocateTexture(saved.memoryReplacement.objectPointer,gpu);cpu=gpu=NULL;return 0;}
static void balanced(void){assert(!players&&!files&&!blocks&&!mapped&&!loaded&&!owner);}
int main(void){char error[192];NgVideoFrame frame;
 NgVideo *video=ngvideo_open(0,error,sizeof(error));assert(video);assert(!ngvideo_open(1,error,sizeof(error)));assert(ngvideo_next(video,&frame)==1&&frame.width==960&&frame.height==544&&frame.data==gpu&&frame.bytes==960u*544u*3u/2u);assert(start_calls==1);
 ngvideo_release(video);
 assert(ngvideo_next(video,&frame)==0&&poll_calls==1);mock_ticks+=20;assert(ngvideo_next(video,&frame)==1&&poll_calls==2);ngvideo_release(video);
 assert(saved.fileReplacement.readOffset(saved.fileReplacement.objectPointer,(uint8_t*)error,1020,100)==4);assert(saved.fileReplacement.readOffset(saved.fileReplacement.objectPointer,(uint8_t*)error,1025,1)<0);
 assert(ngvideo_close(video)==0);balanced();int opening_steps=calls;
 for(int failure=1;failure<=opening_steps;failure++){calls=0;fail_at=failure;mock_ticks+=1;video=ngvideo_open(0,error,sizeof(error));if(video){(void)ngvideo_next(video,&frame);ngvideo_release(video);fail_at=0;assert(ngvideo_close(video)==0);}else{fail_at=0;}balanced();}
 fail_at=0;extra_audio=1;video=ngvideo_open(0,error,sizeof(error));assert(video&&ngvideo_next(video,&frame)<0);assert(!ngvideo_close(video));balanced();extra_audio=0;
 video=ngvideo_open(0,error,sizeof(error));assert(video);
 assert(!saved.memoryReplacement.allocate(saved.memoryReplacement.objectPointer,3,100));assert(ngvideo_next(video,&frame)<0);assert(!ngvideo_close(video));balanced();
 video=ngvideo_open(0,error,sizeof(error));assert(video);
 assert(!saved.memoryReplacement.allocateTexture(saved.memoryReplacement.objectPointer,64,24u*1024u*1024u));assert(ngvideo_next(video,&frame)<0);assert(!ngvideo_close(video));balanced();
 unknown_frame=1;video=ngvideo_open(0,error,sizeof(error));assert(video&&ngvideo_next(video,&frame)<0);assert(!ngvideo_close(video));balanced();unknown_frame=0;
 video=ngvideo_open(0,error,sizeof(error));assert(video&&ngvideo_next(video,&frame)==1);
 saved.memoryReplacement.deallocateTexture(saved.memoryReplacement.objectPointer,gpu);
 assert(mapped==1&&blocks==1&&allocation==gpu); /* decoder free deferred until GPU consumer releases */
 ngvideo_release(video);gpu=NULL;assert(!mapped&&!blocks);assert(!ngvideo_close(video));balanced();
 ready_event=0;video=ngvideo_open(0,error,sizeof(error));assert(video);assert(!ngvideo_next(video,&frame));mock_ticks+=5000;assert(ngvideo_next(video,&frame)<0);assert(!ngvideo_close(video));balanced();ready_event=1;
 video=ngvideo_open(0,error,sizeof(error));assert(video);assert(ngvideo_next(video,&frame)==1);ngvideo_release(video);close_failure=1;assert(ngvideo_close(video)<0);assert(players==1&&blocks==1&&mapped==1&&owner==video);assert(!ngvideo_open(1,error,sizeof(error)));close_failure=0;assert(!ngvideo_close(video));balanced();
 for(int cycle=0;cycle<64;cycle++){video=ngvideo_open(cycle%2,error,sizeof(error));assert(video&&ngvideo_next(video,&frame)==1);ngvideo_release(video);assert(!ngvideo_close(video));balanced();mock_ticks+=42;}
 puts("Native AvPlayer64switch/open/frame/close cycles: allocation/map/module/file owners balanced (host mock)");
 puts("Native AvPlayer actual-SDK host mock: callback memory budget/ownership, ready/start/poll, timestamps, source bounds, stream rejection, timeout, close-failure retention PASS (not decoder/hardware playback)");return 0;}
