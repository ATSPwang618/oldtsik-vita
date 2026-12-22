#ifndef BG_NATIVE_GXM_CONTRACT_H
#define BG_NATIVE_GXM_CONTRACT_H
#include "device.h"
#include <math.h>
static inline int ngxm_validate(uint32_t width,uint32_t height,const NgxmVertex *v,size_t nv,const NgxmBatch *b,size_t nb){
 if(!width||!height||width>NGXM_MAX_DIMENSION||height>NGXM_MAX_DIMENSION||nv>NGXM_MAX_QUADS*4u||nv%4u||nb>NGXM_MAX_QUADS||(!v&&nv)||(!b&&nb))return -1;
 size_t next=0;
 for(size_t i=0;i<nb;i++){
  if(!b[i].quads||b[i].blend>2||b[i].filter>1||b[i].first_quad!=next||b[i].quads>nv/4u-next)return -1;
  next+=b[i].quads;
 }
 if(next!=nv/4u)return -1;
 for(size_t i=0;i<nv;i++){
  if(!isfinite(v[i].x)||!isfinite(v[i].y)||!isfinite(v[i].u)||!isfinite(v[i].v)||v[i].x<0||v[i].y<0||v[i].x>(float)width||v[i].y>(float)height||v[i].u<0||v[i].v<0||v[i].u>1||v[i].v>1)return -1;
 }
 return 0;
}
#endif
