/* Direct audio port API; decoder/mix worker owns this port exclusively. */
#include <psp2/audioout.h>
#include <stdint.h>
#include <stddef.h>
int ngaudio_open(void){
 int port=sceAudioOutOpenPort(SCE_AUDIO_OUT_PORT_TYPE_MAIN,512,48000,SCE_AUDIO_OUT_MODE_STEREO);
 if(port<0)return port;
 int volume[2]={SCE_AUDIO_VOLUME_0DB,SCE_AUDIO_VOLUME_0DB};
 int rc=sceAudioOutSetVolume(port,SCE_AUDIO_VOLUME_FLAG_L_CH|SCE_AUDIO_VOLUME_FLAG_R_CH,volume);
 if(rc<0){sceAudioOutReleasePort(port);return rc;}return port;
}
int ngaudio_write(int port,const int16_t *pcm,size_t samples){
 if(port<0||!pcm||((uintptr_t)pcm&63u)||samples!=1024)return -1;
 return sceAudioOutOutput(port,pcm);
}
int ngaudio_close(int port){
 if(port<0)return 0;
 int drain=sceAudioOutOutput(port,NULL);
 int release=sceAudioOutReleasePort(port);
 return drain<0?drain:release;
}
