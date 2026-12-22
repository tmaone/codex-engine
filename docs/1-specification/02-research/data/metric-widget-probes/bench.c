// Metrics source cost bench for macOS (arm64). Each op timed over N iterations.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <sys/sysctl.h>
#include <sys/socket.h>
#include <net/if.h>
#include <net/if_dl.h>
#include <net/route.h>
#include <ifaddrs.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <libproc.h>
#include <mach/mach.h>
#include <mach/mach_host.h>
#include <mach/processor_info.h>
#include <mach/vm_statistics.h>
#include <IOKit/IOKitLib.h>
#include <IOKit/ps/IOPowerSources.h>
#include <IOKit/ps/IOPSKeys.h>
typedef struct __IOHIDEventSystemClient *IOHIDEventSystemClientRef;
typedef struct __IOHIDServiceClient *IOHIDServiceClientRef;
typedef struct __IOHIDEvent *IOHIDEventRef;
extern IOHIDEventSystemClientRef IOHIDEventSystemClientCreateSimpleClient(CFAllocatorRef);
extern CFArrayRef IOHIDEventSystemClientCopyServices(IOHIDEventSystemClientRef);
extern IOHIDEventRef IOHIDServiceClientCopyEvent(IOHIDServiceClientRef, int64_t, int32_t, int64_t);
extern double IOHIDEventGetFloatValue(IOHIDEventRef, int32_t);
extern CFTypeRef IOHIDServiceClientCopyProperty(IOHIDServiceClientRef, CFStringRef);
#include <CoreFoundation/CoreFoundation.h>

static double now_ns(void){ return (double)clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW); }

static double bench_us(const char *name, int iters, void (*fn)(void)) {
    for (int i=0;i<10;i++) fn();
    double t0=now_ns();
    for (int i=0;i<iters;i++) fn();
    double t1=now_ns();
    double us=(t1-t0)/iters/1000.0;
    printf("BENCH %-34s %9.2f us/op  (%d iters)\n", name, us, iters);
    return us;
}

// ---------- ops ----------
static integer_t *cpuinfo=NULL; static natural_t cpuinfo_n=0;
static void op_host_processor_info(void){
    natural_t n=0; processor_info_array_t info=NULL; mach_msg_type_number_t cnt=0;
    kern_return_t kr = host_processor_info(mach_host_self(), PROCESSOR_CPU_LOAD_INFO, &n, &info, &cnt);
    if (kr==KERN_SUCCESS){ if(cpuinfo) vm_deallocate(mach_task_self(),(vm_address_t)cpuinfo,(vm_size_t)(cpuinfo_n*sizeof(integer_t))); cpuinfo=info; cpuinfo_n=cnt; }
}
static void op_host_statistics64(void){
    vm_statistics64_data_t vm; mach_msg_type_number_t c=HOST_VM_INFO64_COUNT;
    host_statistics64(mach_host_self(), HOST_VM_INFO64, (host_info64_t)&vm, &c);
}
static void op_host_statistics32(void){
    vm_statistics_data_t vm; mach_msg_type_number_t c=HOST_VM_INFO_COUNT;
    host_statistics(mach_host_self(), HOST_VM_INFO, (host_info_t)&vm, &c);
}
static void op_sysctl_swapusage(void){ struct xsw_usage v; size_t l=sizeof v; sysctlbyname("vm.swapusage",&v,&l,NULL,0); }
static void op_sysctl_loadavg(void){ struct loadavg la; size_t l=sizeof la; sysctlbyname("vm.loadavg",&la,&l,NULL,0); }
static void op_sysctl_memsize(void){ uint64_t v; size_t l=sizeof v; sysctlbyname("hw.memsize",&v,&l,NULL,0); }
static void op_getloadavg(void){ double a[3]; getloadavg(a,3); }
static void op_getifaddrs(void){ struct ifaddrs *ifa; if(getifaddrs(&ifa)==0){ for(struct ifaddrs*p=ifa;p;p=p->ifa_next){ if(p->ifa_addr && p->ifa_addr->sa_family==AF_LINK){} } freeifaddrs(ifa);} }
static int sysctl_netrt_ok=0;
static void op_sysctl_netrt(void){
    int mib[6]={CTL_NET,PF_ROUTE,0,0,NET_RT_IFLIST2,0}; size_t len=0;
    if(sysctl(mib,6,NULL,&len,NULL,0)!=0) return;
    char *buf=malloc(len); if(!buf) return;
    if(sysctl(mib,6,buf,&len,NULL,0)==0){ char *p=buf,*end=buf+len; while(p<end){ struct if_msghdr *ifm=(struct if_msghdr*)p; if(ifm->ifm_type==RTM_IFINFO2){ struct if_msghdr2 *m=(struct if_msghdr2*)p; (void)m->ifm_data.ifi_ibytes; } p+=ifm->ifm_msglen; } sysctl_netrt_ok=1; }
    free(buf);
}
static io_iterator_t iosvc=0;
static void op_iokit_gpu_enum(void){
    io_iterator_t it=0; if(IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("IOAccelerator"), &it)==KERN_SUCCESS){ io_object_t o; while((o=IOIteratorNext(it))) IOObjectRelease(o); IOObjectRelease(it);} }
static io_registry_entry_t gpu_entry=0;
static void op_iokit_gpu_stat(void){
    if(!gpu_entry){ return; } CFPropertyListRef pl=(CFPropertyListRef)IORegistryEntryCreateCFProperty(gpu_entry, CFSTR("PerformanceStatistics"), kCFAllocatorDefault, 0); if(pl) CFRelease(pl); }
static io_registry_entry_t blk_iter_svc=0;
static void op_iokit_blockstat(void){
    io_iterator_t it=0; if(IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("IOBlockStorageDriver"), &it)!=KERN_SUCCESS) return;
    io_object_t o; while((o=IOIteratorNext(it))){ CFPropertyListRef pl=(CFPropertyListRef)IORegistryEntryCreateCFProperty(o, CFSTR("Statistics"), kCFAllocatorDefault, 0); if(pl) CFRelease(pl); IOObjectRelease(o);} IOObjectRelease(it);
}
static void op_iops(void){ CFTypeRef b=IOPSCopyPowerSourcesInfo(); if(b){ CFArrayRef l=IOPSCopyPowerSourcesList(b); if(l){ CFIndex n=CFArrayGetCount(l); for(CFIndex i=0;i<n;i++){ CFDictionaryRef d=IOPSGetPowerSourceDescription(b, CFArrayGetValueAtIndex(l,i)); (void)d; } CFRelease(l);} CFRelease(b);} }
static int hid_svc_count=0, hid_events=0; static double hid_sum=0;
static void op_hid_temp(void){
    IOHIDEventSystemClientRef c=IOHIDEventSystemClientCreateSimpleClient(kCFAllocatorDefault);
    if(!c) return;
    CFArrayRef svcs=IOHIDEventSystemClientCopyServices(c);
    hid_svc_count=0; hid_events=0; hid_sum=0;
    if(svcs){
        CFIndex n=CFArrayGetCount(svcs); hid_svc_count=(int)n;
        for(CFIndex i=0;i<n;i++){
            IOHIDServiceClientRef s=(IOHIDServiceClientRef)CFArrayGetValueAtIndex(svcs,i);
            CFTypeRef prod=IOHIDServiceClientCopyProperty(s,CFSTR("Product"));
            if(prod) CFRelease(prod);
            IOHIDEventRef ev=IOHIDServiceClientCopyEvent(s, 15 /*kIOHIDEventTypeTemperature*/, 0, 0);
            if(ev){ double v=IOHIDEventGetFloatValue(ev, 15<<16); hid_sum+=v; hid_events++; CFRelease(ev);} 
        }
        CFRelease(svcs);
    }
    CFRelease(c);
}

// ---------- main ----------
static natural_t ncpu=0; static processor_info_array_t pi=NULL; static mach_msg_type_number_t pic=0;
int main(int argc,char**argv){
    int iters = argc>1? atoi(argv[1]) : 2000;

    // CPU info shape
    kern_return_t kr=host_processor_info(mach_host_self(), PROCESSOR_CPU_LOAD_INFO, &ncpu, &pi, &pic);
    printf("host_processor_info kr=%d ncpu=%u count=%u (per-cpu ints=%.1f, CPU_STATE_MAX=%d)\n", kr, ncpu, pic, (double)pic/ncpu, CPU_STATE_MAX);
    if(kr==KERN_SUCCESS){
        printf("CPU0 ticks: user=%d sys=%d idle=%d nice=%d\n", pi[0],pi[1],pi[2],pi[3]);
    }
    vm_statistics64_data_t vms; mach_msg_type_number_t vmc=HOST_VM_INFO64_COUNT; host_statistics64(mach_host_self(), HOST_VM_INFO64,(host_info64_t)&vms,&vmc);
    uint64_t mem=0; size_t ml=sizeof mem; sysctlbyname("hw.memsize",&mem,&ml,NULL,0);
    printf("vm: page=%u free=%u active=%u inactive=%u wired=%u purgeable=%u speculative=%u compressor=%u internal=%u external=%u\n",
        vms.free_count+vms.active_count, vms.free_count, vms.active_count, vms.inactive_count, vms.wire_count, vms.purgeable_count, vms.speculative_count, vms.compressor_page_count, vms.internal_page_count, vms.external_page_count);
    printf("hw.memsize=%llu  swap: ", (unsigned long long)mem);
    struct xsw_usage sx; size_t sl=sizeof sx; if(sysctlbyname("vm.swapusage",&sx,&sl,NULL,0)==0) printf("total=%llu used=%llu\n",(unsigned long long)sx.xsu_total,(unsigned long long)sx.xsu_used);
    struct loadavg la; size_t lal=sizeof la; sysctlbyname("vm.loadavg",&la,&lal,NULL,0);
    printf("loadavg: %.2f %.2f %.2f\n", la.ldavg[0]/(double)la.fscale, la.ldavg[1]/(double)la.fscale, la.ldavg[2]/(double)la.fscale);

    // timings, native ops
    bench_us("host_processor_info", iters, op_host_processor_info);
    bench_us("host_statistics64 VM_INFO64", iters, op_host_statistics64);
    bench_us("host_statistics VM_INFO32", iters, op_host_statistics32);
    bench_us("sysctl vm.swapusage", iters, op_sysctl_swapusage);
    bench_us("sysctl vm.loadavg", iters, op_sysctl_loadavg);
    bench_us("sysctl hw.memsize", iters, op_sysctl_memsize);
    bench_us("getloadavg", iters, op_getloadavg);
    bench_us("getifaddrs", iters/4?iters:iters, op_getifaddrs);
    bench_us("sysctl NET_RT_IFLIST2", iters, op_sysctl_netrt);
    bench_us("iokit enumerate IOAccelerator", iters, op_iokit_gpu_enum);
    bench_us("iokit block driver stats (all)", iters, op_iokit_blockstat);
    bench_us("IOPSCopyPowerSourcesInfo", iters, op_iops);
    bench_us("IOHIDEventSystemClient create+list", iters/4+1, op_hid_temp);
    printf("HID: services=%d temp_events=%d sum=%.2f\n", hid_svc_count, hid_events, hid_sum);

    // GPU stat on held entry
    io_iterator_t it=0; if(IOServiceGetMatchingServices(kIOMainPortDefault, IOServiceMatching("IOAccelerator"), &it)==KERN_SUCCESS){ gpu_entry=IOIteratorNext(it); IOObjectRelease(it);} 
    if(gpu_entry){ bench_us("iokit gpu PerformanceStatistics", iters, op_iokit_gpu_stat);
        CFDictionaryRef ps=(CFDictionaryRef)IORegistryEntryCreateCFProperty(gpu_entry, CFSTR("PerformanceStatistics"), kCFAllocatorDefault, 0);
        if(ps){ printf("GPU PerformanceStatistics keys: "); CFIndex n=CFDictionaryGetCount(ps); const void**ks=malloc(n*sizeof(void*)); CFDictionaryGetKeysAndValues(ps,ks,NULL); for(CFIndex i=0;i<n;i++){ char b[128]; CFStringGetCString(ks[i],b,128,kCFStringEncodingUTF8); printf("%s | ",b);} printf("\n"); }
    } else printf("NO IOAccelerator entry\n");

    // proc enumeration
    int pids[8192]; int np=proc_listallpids(pids, sizeof pids);
    printf("proc_listallpids=%d\n", np);
    // taskinfo
    int readable=0; double t0=now_ns();
    for(int i=0;i<np;i++){ struct proc_taskinfo ti; if(proc_pidinfo(pids[i], PROC_PIDTASKINFO, 0, &ti, sizeof ti)==sizeof ti) readable++; }
    double t1=now_ns();
    printf("BENCH proc_pidinfo TASKINFO all pids  %9.2f us total, %.2f us/pid (read %d/%d)\n",(t1-t0)/1000.0,(t1-t0)/1000.0/np,readable,np);
    readable=0; t0=now_ns();
    for(int i=0;i<np;i++){ struct rusage_info_v6 ri; if(proc_pid_rusage(pids[i], RUSAGE_INFO_V6, (rusage_info_t*)&ri)==0) readable++; }
    t1=now_ns();
    printf("BENCH proc_pid_rusage V6 all pids       %9.2f us total, %.2f us/pid (read %d/%d)\n",(t1-t0)/1000.0,(t1-t0)/1000.0/np,readable,np);
    t0=now_ns(); np=proc_listallpids(pids,sizeof pids); t1=now_ns();
    printf("BENCH proc_listallpids                  %9.2f us\n",(t1-t0)/1000.0);
    return 0;
}
