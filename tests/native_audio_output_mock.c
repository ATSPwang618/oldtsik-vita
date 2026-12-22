/* Production audio port bridge, actual SDK declarations, host fake syscalls. */
#include <assert.h>
#include <stdio.h>
#include <psp2/audioout.h>
#include "../native/platform/system/audio.c"
static int opened,closed,drained,writes,fail_open,fail_volume,fail_write,fail_drain;
int sceAudioOutOpenPort(SceAudioOutPortType type,int len,int freq,SceAudioOutMode mode){assert(type==SCE_AUDIO_OUT_PORT_TYPE_MAIN&&len==512&&freq==48000&&mode==SCE_AUDIO_OUT_MODE_STEREO);if(fail_open)return -17;opened++;return 21;}
int sceAudioOutSetVolume(int port,SceAudioOutChannelFlag ch,int *volume){assert(port==21&&ch==3&&volume[0]==32768&&volume[1]==32768);return fail_volume?-18:0;}
int sceAudioOutOutput(int port,const void *data){assert(port==21);if(!data){drained++;return fail_drain?-20:0;}writes++;return fail_write?-19:0;}
int sceAudioOutReleasePort(int port){assert(port==21);closed++;return 0;}
int main(void){
 _Alignas(64) int16_t pcm[1024]={0};fail_open=1;assert(ngaudio_open()==-17);assert(opened==0&&closed==0);fail_open=0;
 fail_volume=1;assert(ngaudio_open()==-18);assert(opened==1&&closed==1);fail_volume=0;
 int port=ngaudio_open();assert(port==21);assert(ngaudio_write(port,pcm,1024)==0&&writes==1);
 assert(ngaudio_write(port,pcm+1,1024)<0&&writes==1);
 assert(ngaudio_write(port,NULL,1024)<0&&ngaudio_write(port,pcm,1023)<0&&ngaudio_write(-1,pcm,1024)<0&&writes==1);
 fail_write=1;assert(ngaudio_write(port,pcm,1024)==-19);fail_write=0;
 fail_drain=1;assert(ngaudio_close(port)==-20);assert(closed==2&&drained==1);assert(ngaudio_close(-1)==0);
 puts("Native S16 stereo48k port: init/volume cleanup, blocking write, bounds, drain/release errors PASS (host SDK mock, not audible device test)");return 0;
}
