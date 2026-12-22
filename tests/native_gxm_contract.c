#include "../native/platform/gxm/contract.h"
#include <assert.h>
#include <stdio.h>
int main(void){
 NgxmVertex v[8]={{0,0,0,0,{255,255,255,255}}};
 NgxmBatch b[2]={{0,1,0,0,1},{0,1,0,1,1}};
 assert(!ngxm_validate(960,544,v,8,b,2));
 assert(!ngxm_validate(960,544,NULL,0,NULL,0));
 assert(ngxm_validate(0,544,v,8,b,2)<0);
 assert(ngxm_validate(960,544,NULL,8,b,2)<0);
 assert(ngxm_validate(960,544,v,7,b,2)<0);
 b[1].first_quad=0;assert(ngxm_validate(960,544,v,8,b,2)<0);b[1].first_quad=1;
 b[1].quads=UINT32_MAX;assert(ngxm_validate(960,544,v,8,b,2)<0);b[1].quads=1;
 b[0].blend=3;assert(ngxm_validate(960,544,v,8,b,2)<0);b[0].blend=1;
 b[0].filter=2;assert(ngxm_validate(960,544,v,8,b,2)<0);b[0].filter=0;
 v[0].u=NAN;assert(ngxm_validate(960,544,v,8,b,2)<0);v[0].u=0;
 v[0].x=961;assert(ngxm_validate(960,544,v,8,b,2)<0);v[0].x=0;
 assert(ngxm_validate(960,544,v,8,b,1)<0);
 puts("Native GXM FFI range/state/geometry contract: PASS (host, no hardware)");return 0;
}
