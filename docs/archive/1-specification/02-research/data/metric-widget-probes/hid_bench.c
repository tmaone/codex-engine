#include <stdio.h>
#include <time.h>
#include <unistd.h>
#include <CoreFoundation/CoreFoundation.h>
typedef struct __IOHIDEventSystemClient *IOHIDEventSystemClientRef;
typedef struct __IOHIDServiceClient *IOHIDServiceClientRef;
typedef struct __IOHIDEvent *IOHIDEventRef;
extern IOHIDEventSystemClientRef IOHIDEventSystemClientCreate(CFAllocatorRef);
extern int IOHIDEventSystemClientSetMatching(IOHIDEventSystemClientRef, CFDictionaryRef);
extern CFArrayRef IOHIDEventSystemClientCopyServices(IOHIDEventSystemClientRef);
extern IOHIDEventRef IOHIDServiceClientCopyEvent(IOHIDServiceClientRef, int64_t, int32_t, int64_t);
extern double IOHIDEventGetFloatValue(IOHIDEventRef, int32_t);
extern CFTypeRef IOHIDServiceClientCopyProperty(IOHIDServiceClientRef, CFStringRef);
static double now_ns(void){ struct timespec t; clock_gettime(CLOCK_MONOTONIC,&t); return t.tv_sec*1e9+t.tv_nsec; }
int main(void){
    double t0=now_ns();
    IOHIDEventSystemClientRef c = IOHIDEventSystemClientCreate(kCFAllocatorDefault);
    CFNumberRef page = CFNumberCreate(kCFAllocatorDefault, kCFNumberIntType, (int[]){0xff00});
    CFNumberRef usage = CFNumberCreate(kCFAllocatorDefault, kCFNumberIntType, (int[]){0x0005});
    const void *keys[2] = {CFSTR("PrimaryUsagePage"), CFSTR("PrimaryUsage")};
    const void *vals[2] = {page, usage};
    CFDictionaryRef m = CFDictionaryCreate(kCFAllocatorDefault, keys, vals, 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    IOHIDEventSystemClientSetMatching(c, m);
    double t1=now_ns();
    printf("create+setMatching: %.1f ms\n", (t1-t0)/1e6);
    int iters=200; int ev=0;
    for(int k=0;k<iters;k++){
        CFArrayRef svcs = IOHIDEventSystemClientCopyServices(c);
        if(!svcs) continue;
        CFIndex n=CFArrayGetCount(svcs); ev=0;
        for(CFIndex i=0;i<n;i++){
            IOHIDServiceClientRef s=(IOHIDServiceClientRef)CFArrayGetValueAtIndex(svcs,i);
            IOHIDEventRef e=IOHIDServiceClientCopyEvent(s,15,0,0);
            if(e){ IOHIDEventGetFloatValue(e,15<<16); ev++; CFRelease(e);} 
        }
        CFRelease(svcs);
    }
    double t2=now_ns();
    printf("per-sample CopyServices+%d events: %.2f us (%.1f us per sensor), %d events\n", ev, (t2-t1)/iters/1000.0, (t2-t1)/iters/1000.0/(ev?ev:1), ev);
    return 0;
}
