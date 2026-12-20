// Linux /proc and /sys read cost bench (musl static). Times open+read+close per file.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <dirent.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>

static double now_ns(void){ struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts); return ts.tv_sec*1e9 + ts.tv_nsec; }

static long read_all(const char *path, char *buf, size_t cap){
    int fd = open(path, O_RDONLY);
    if (fd < 0) return -1;
    ssize_t n = read(fd, buf, cap-1);
    close(fd);
    if (n < 0) return -1;
    buf[n] = 0; return n;
}

static void bench(const char *path, int iters){
    char buf[65536]; long n = read_all(path, buf, sizeof buf);
    if (n < 0){ printf("BENCH %-40s MISSING\n", path); return; }
    double t0 = now_ns();
    for (int i=0;i<iters;i++) read_all(path, buf, sizeof buf);
    double t1 = now_ns();
    printf("BENCH %-40s %8.1f us/sample  (%ld bytes)\n", path, (t1-t0)/iters/1000.0, n);
}

static int count_entries(const char *dir){
    DIR *d = opendir(dir); if(!d) return -1; struct dirent *e; int n=0;
    while((e=readdir(d))) if (e->d_name[0] != '.') n++;
    closedir(d); return n;
}

int main(int argc, char **argv){
    int iters = argc>1? atoi(argv[1]) : 2000;
    char buf[65536];
    // shape check
    long n = read_all("/proc/stat", buf, sizeof buf);
    if (n>0){ int lines=0; for(char*p=buf;*p;p++) if(*p=='\n') lines++; printf("/proc/stat lines=%d first=%.60s\n", lines, buf); }
    n = read_all("/proc/diskstats", buf, sizeof buf);
    if (n>0){ int lines=0; for(char*p=buf;*p;p++) if(*p=='\n') lines++; printf("/proc/diskstats lines=%d\n", lines); }
    n = read_all("/proc/net/dev", buf, sizeof buf);
    if (n>0){ int lines=0; for(char*p=buf;*p;p++) if(*p=='\n') lines++; printf("/proc/net/dev lines=%d\n", lines); }
    printf("cpus online: %d\n", count_entries("/sys/devices/system/cpu/"));
    printf("hwmon=%d thermal=%d power_supply=%d drm=%d\n", count_entries("/sys/class/hwmon"), count_entries("/sys/class/thermal"), count_entries("/sys/class/power_supply"), count_entries("/sys/class/drm"));

    bench("/proc/stat", iters);
    bench("/proc/meminfo", iters);
    bench("/proc/loadavg", iters);
    bench("/proc/diskstats", iters);
    bench("/proc/net/dev", iters);
    bench("/proc/self/stat", iters);
    bench("/proc/self/statm", iters);
    bench("/proc/self/status", iters);
    bench("/proc/self/io", iters);
    bench("/proc/vmstat", iters);
    bench("/proc/pressure/cpu", iters);
    bench("/proc/pressure/memory", iters);
    bench("/proc/pressure/io", iters);
    bench("/proc/uptime", iters);
    bench("/sys/class/net/eth0/statistics/rx_bytes", iters);
    bench("/sys/class/net/loopback/statistics/rx_bytes", iters);
    bench("/sys/devices/system/cpu/online", iters);

    // per-process: /proc/<pid>/stat for every numeric dir
    DIR *d = opendir("/proc"); if (d){ struct dirent *e; int np=0, ok=0; char path[64];
        double t0 = now_ns();
        while((e=readdir(d))){ if (e->d_name[0] < '1' || e->d_name[0] > '9') continue; np++; snprintf(path,sizeof path,"/proc/%s/stat",e->d_name); if(read_all(path,buf,sizeof buf)>0) ok++; }
        double t1 = now_ns(); closedir(d);
        printf("BENCH /proc/<pid>/stat all pids                %8.1f us total, %.2f us/pid (read %d/%d)\n",(t1-t0)/1000.0,(t1-t0)/1000.0/np,ok,np);
    }
    // open fd count as a scan proxy
    printf("open fds max: %ld\n", sysconf(_SC_OPEN_MAX));
    return 0;
}
