/* R11 watcher probe: kqueue EVFILT_VNODE and FSEvents on macOS 27.3.1 (26C91) arm64.
 * Tests, in one scratch directory:
 *   A kqueue on a directory: create / modify / rename / unlink a file; latency, count, flags
 *   B kqueue on the file inode: atomic rename-over and unlink; does the watch detach?
 *   C FSEvents (file-events flag) on the directory: same ops; latency, coalescing, flags
 *   D burst: create N=5000 files; events received vs files created, for kqueue and FSEvents
 * Usage: ./r11_watch <scratchdir> <N>
 * Writes only under <scratchdir>/w*.jsonl
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
#include <dirent.h>
#include <sys/event.h>
#include <sys/time.h>
#include <sys/stat.h>
#include <CoreFoundation/CoreFoundation.h>
#include <CoreServices/CoreServices.h>

static double now_ms(void) {
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6;
}
static void msleep(int ms) { struct timespec ts = { ms / 1000, (ms % 1000) * 1000000L }; nanosleep(&ts, NULL); }

/* ---------- FSEvents capture ---------- */
#define MAXEV 40000
typedef struct { char path[512]; FSEventStreamEventFlags flags; FSEventStreamEventId id; double t_ms; } fev_t;
static fev_t g_ev[MAXEV];
static volatile int g_nev = 0;
static double g_t0 = 0;

static void fe_cb(ConstFSEventStreamRef stream, void *info, size_t n,
                  void *paths, const FSEventStreamEventFlags flags[],
                  const FSEventStreamEventId ids[]) {
    double t = now_ms() - g_t0;
    char **p = (char **)paths;
    for (size_t i = 0; i < n && g_nev < MAXEV; i++) {
        snprintf(g_ev[g_nev].path, sizeof g_ev[g_nev].path, "%s", p[i]);
        g_ev[g_nev].flags = flags[i]; g_ev[g_nev].id = ids[i]; g_ev[g_nev].t_ms = t;
        g_nev++;
    }
}

static void flags_json(FSEventStreamEventFlags f, char *out, size_t n) {
    out[0] = 0;
#define F(x, s) if (f & x) { strncat(out, s, n - strlen(out) - 1); strncat(out, "|", n - strlen(out) - 1); }
    F(kFSEventStreamEventFlagMustScanSubDirs, "MustScanSubDirs")
    F(kFSEventStreamEventFlagUserDropped, "UserDropped")
    F(kFSEventStreamEventFlagKernelDropped, "KernelDropped")
    F(kFSEventStreamEventFlagEventIdsWrapped, "EventIdsWrapped")
    F(kFSEventStreamEventFlagHistoryDone, "HistoryDone")
    F(kFSEventStreamEventFlagRootChanged, "RootChanged")
    F(kFSEventStreamEventFlagMount, "Mount")
    F(kFSEventStreamEventFlagUnmount, "Unmount")
    F(kFSEventStreamEventFlagItemCreated, "ItemCreated")
    F(kFSEventStreamEventFlagItemRemoved, "ItemRemoved")
    F(kFSEventStreamEventFlagItemInodeMetaMod, "ItemInodeMetaMod")
    F(kFSEventStreamEventFlagItemRenamed, "ItemRenamed")
    F(kFSEventStreamEventFlagItemModified, "ItemModified")
    F(kFSEventStreamEventFlagItemFinderInfoMod, "ItemFinderInfoMod")
    F(kFSEventStreamEventFlagItemChangeOwner, "ItemChangeOwner")
    F(kFSEventStreamEventFlagItemXattrMod, "ItemXattrMod")
    F(kFSEventStreamEventFlagItemIsFile, "ItemIsFile")
    F(kFSEventStreamEventFlagItemIsDir, "ItemIsDir")
    F(kFSEventStreamEventFlagItemIsSymlink, "ItemIsSymlink")
#undef F
    size_t l = strlen(out); if (l) out[l-1] = 0;
}

static FSEventStreamRef fe_start(const char *dir, double latency, int noddefer) {
    CFStringRef path = CFStringCreateWithCString(NULL, dir, kCFStringEncodingUTF8);
    CFArrayRef paths = CFArrayCreate(NULL, (const void **)&path, 1, &kCFTypeArrayCallBacks);
    FSEventStreamContext ctx = {0, NULL, NULL, NULL, NULL};
    FSEventStreamCreateFlags fl = kFSEventStreamCreateFlagFileEvents;
    if (noddefer) fl |= kFSEventStreamCreateFlagNoDefer;
    FSEventStreamRef s = FSEventStreamCreate(NULL, fe_cb, &ctx, paths,
                          kFSEventStreamEventIdSinceNow, (CFTimeInterval)latency, fl);
    FSEventStreamScheduleWithRunLoop(s, CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
    FSEventStreamStart(s);
    CFRelease(paths); CFRelease(path);
    return s;
}
static void fe_pump(double seconds) {
    double end = now_ms() + seconds * 1000.0;
    while (now_ms() < end) CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.002, false);
}
static int fe_wait_for_count(int want, double max_s) {
    double end = now_ms() + max_s * 1000.0;
    while (g_nev < want && now_ms() < end) CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.002, false);
    return g_nev;
}

/* ---------- kqueue helpers ---------- */
static int kq_watch_dir(const char *dir) {
    int kq = kqueue();
    int fd = open(dir, O_RDONLY | O_DIRECTORY);
    struct kevent ke;
    EV_SET(&ke, fd, EVFILT_VNODE,
           EV_ADD | EV_CLEAR | EV_ENABLE,
           NOTE_WRITE | NOTE_DELETE | NOTE_RENAME | NOTE_EXTEND | NOTE_ATTRIB | NOTE_LINK | NOTE_REVOKE,
           0, NULL);
    if (kevent(kq, &ke, 1, NULL, 0, NULL) != 0) { perror("kevent add dir"); }
    return kq; /* fd leaked deliberately: watch lives for the process */
}
static int kq_watch_file(const char *path) {
    int kq = kqueue();
    int fd = open(path, O_RDONLY);
    struct kevent ke;
    EV_SET(&ke, fd, EVFILT_VNODE,
           EV_ADD | EV_CLEAR | EV_ENABLE,
           NOTE_WRITE | NOTE_DELETE | NOTE_RENAME | NOTE_EXTEND | NOTE_ATTRIB | NOTE_LINK | NOTE_REVOKE,
           0, NULL);
    if (kevent(kq, &ke, 1, NULL, 0, NULL) != 0) { perror("kevent add file"); }
    return kq;
}
static int kq_drain(int kq, double timeout_s, char *flagsout, size_t fo, uint32_t *ffout) {
    struct timespec ts = { (time_t)timeout_s, (long)((timeout_s - (time_t)timeout_s) * 1e9) };
    struct kevent kev[16];
    int n = kevent(kq, NULL, 0, kev, 16, &ts);
    flagsout[0] = 0; *ffout = 0;
    for (int i = 0; i < n; i++) {
        *ffout |= (uint32_t)kev[i].fflags;
        if (kev[i].fflags & NOTE_WRITE) strncat(flagsout, "NOTE_WRITE|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_EXTEND) strncat(flagsout, "NOTE_EXTEND|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_ATTRIB) strncat(flagsout, "NOTE_ATTRIB|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_LINK) strncat(flagsout, "NOTE_LINK|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_RENAME) strncat(flagsout, "NOTE_RENAME|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_DELETE) strncat(flagsout, "NOTE_DELETE|", fo - strlen(flagsout) - 1);
        if (kev[i].fflags & NOTE_REVOKE) strncat(flagsout, "NOTE_REVOKE|", fo - strlen(flagsout) - 1);
    }
    if (n > 0) { size_t l = strlen(flagsout); if (l) flagsout[l-1] = 0; }
    return n;
}
static void write_file(const char *path, const char *s) {
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd >= 0) { ssize_t w = write(fd, s, strlen(s)); (void)w; close(fd); }
}
static void write_file_big(const char *path, size_t n) {
    int fd = open(path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd < 0) return;
    char *b = malloc(n); memset(b, 'x', n);
    ssize_t w = write(fd, b, n); (void)w; free(b); close(fd);
}

int main(int argc, char **argv) {
    const char *base = argc > 1 ? argv[1] : ".";
    int N = argc > 2 ? atoi(argv[2]) : 5000;
    char dir[512], p1[600], p2[600], p3[600];
    snprintf(dir, sizeof dir, "%s/w", base);
    mkdir(dir, 0755);
    snprintf(p1, sizeof p1, "%s/f1.txt", dir);
    snprintf(p2, sizeof p2, "%s/f2.txt", dir);
    snprintf(p3, sizeof p3, "%s/f3.txt", dir);
    unlink(p1); unlink(p2); unlink(p3);
    printf("{\"probe\":\"R11-watch\",\"date\":\"2026-12-22\",\"host\":\"macOS 27.3.1 26C91 arm64\",\"dir\":\"%s\"}\n", dir);

    /* ---------- A: kqueue on the directory ---------- */
    int kqd = kq_watch_dir(dir);
    kq_drain(kqd, 0.05, (char[64]){0}, 64, &(uint32_t){0}); /* settle */
    struct { const char *op; } ops[5] = {{"create"},{"append_4k"},{"utimes"},{"rename"},{"unlink"}};
    for (int i = 0; i < 5; i++) {
        double t = now_ms();
        if (i == 0) write_file(p1, "a");
        else if (i == 1) { int fd = open(p1, O_WRONLY | O_APPEND); write(fd, "zzzz", 4); close(fd); write_file_big(p1, 4096); }
        else if (i == 2) { struct timespec tt[2] = {{1700000000, 0}, {1700000000, 0}}; utimensat(AT_FDCWD, p1, tt, 0); }
        else if (i == 3) rename(p1, p2);
        else if (i == 4) unlink(p2);
        char fl[128]; uint32_t ff;
        int n = kq_drain(kqd, 0.25, fl, sizeof fl, &ff);
        double lat = now_ms() - t;
        printf("{\"test\":\"kqueue_dir\",\"op\":\"%s\",\"events\":%d,\"latency_ms\":%.2f,\"fflags\":%u,\"flags\":\"%s\"}\n",
               ops[i].op, n, lat, ff, fl);
        double t2 = now_ms();
        char fl2[128]; uint32_t ff2;
        int n2 = kq_drain(kqd, 0.05, fl2, sizeof fl2, &ff2);
        printf("{\"test\":\"kqueue_dir\",\"op\":\"%s_duplicate_check\",\"events_after\":%d,\"waited_ms\":%.2f}\n",
               ops[i].op, n2, now_ms() - t2);
    }

    /* ---------- B: kqueue on the file inode ---------- */
    write_file(p1, "b0");
    int kqf = kq_watch_file(p1);
    kq_drain(kqf, 0.02, (char[64]){0}, 64, &(uint32_t){0});
    write_file(p1, "b1"); /* in-place write: same inode */
    char fl[128]; uint32_t ff; double t = now_ms();
    int n = kq_drain(kqf, 0.25, fl, sizeof fl, &ff);
    printf("{\"test\":\"kqueue_file\",\"op\":\"inplace_truncate_write\",\"events\":%d,\"latency_ms\":%.2f,\"flags\":\"%s\"}\n", n, now_ms()-t, fl);
    write_file(p3, "b2"); rename(p3, p1); /* atomic replace: new inode */
    t = now_ms(); n = kq_drain(kqf, 0.25, fl, sizeof fl, &ff);
    printf("{\"test\":\"kqueue_file\",\"op\":\"atomic_rename_over\",\"events\":%d,\"latency_ms\":%.2f,\"flags\":\"%s\"}\n", n, now_ms()-t, fl);
    /* and the directory watch must see the rename */
    t = now_ms(); n = kq_drain(kqd, 0.25, fl, sizeof fl, &ff);
    printf("{\"test\":\"kqueue_dir_after_atomic\",\"op\":\"rename_in\",\"events\":%d,\"latency_ms\":%.2f,\"flags\":\"%s\"}\n", n, now_ms()-t, fl);
    unlink(p1);
    t = now_ms(); n = kq_drain(kqf, 0.25, fl, sizeof fl, &ff);
    printf("{\"test\":\"kqueue_file\",\"op\":\"unlink_path\",\"events\":%d,\"latency_ms\":%.2f,\"flags\":\"%s\"}\n", n, now_ms()-t, fl);
    kq_drain(kqd, 0.05, (char[64]){0}, 64, &(uint32_t){0});

    /* ---------- C: FSEvents ---------- */
    double fe_lat = argc > 3 ? atof(argv[3]) : 0.05;
    int fe_nd = argc > 4 ? atoi(argv[4]) : 1;
    printf("{\"test\":\"fsevents_config\",\"latency_param_s\":%.4f,\"no_defer\":%d}\n", fe_lat, fe_nd);
    g_nev = 0; g_t0 = now_ms();
    FSEventStreamRef fe = fe_start(dir, fe_lat, fe_nd);
    fe_pump(0.3);
    g_nev = 0;
    struct { const char *op; double lat; int cnt; FSEventStreamEventFlags fl; } res[5];
    for (int i = 0; i < 5; i++) {
        int want = g_nev + 1;
        double t0 = now_ms();
        if (i == 0) write_file(p1, "c");
        else if (i == 1) { int fd = open(p1, O_WRONLY | O_APPEND); write(fd, "zzzz", 4); close(fd); }
        else if (i == 2) { struct timespec tt[2] = {{1700000000, 0}, {1700000000, 0}}; utimensat(AT_FDCWD, p1, tt, 0); }
        else if (i == 3) rename(p1, p2);
        else if (i == 4) unlink(p2);
        fe_wait_for_count(want, 2.0);
        res[i].lat = now_ms() - t0;
        fe_pump(0.2);
        res[i].cnt = g_nev - (want - 1);
        res[i].fl = 0;
        printf("{\"test\":\"fsevents\",\"op\":\"%s\",\"events\":%d,\"latency_ms\":%.2f,\"paths\":[", ops[i].op, res[i].cnt, res[i].lat);
        for (int k = 0; k < 16 && k < res[i].cnt; k++) {
            char fjs[256]; flags_json(g_ev[want - 1 + k].flags, fjs, sizeof fjs);
            printf("%s{\"path\":\"%s\",\"flags\":\"%s\"}", k ? "," : "", g_ev[want-1+k].path, fjs);
        }
        printf("]}\n");
    }

    /* ---------- D: burst of N files ---------- */
    /* kqueue on dir: how many events? (EV_CLEAR, one event per drain) */
    int kqburst = kq_watch_dir(dir);
    kq_drain(kqburst, 0.02, (char[64]){0}, 64, &(uint32_t){0});
    double tb = now_ms();
    for (int i = 0; i < N; i++) {
        char p[600]; snprintf(p, sizeof p, "%s/b%05d", dir, i);
        write_file(p, "");
    }
    double create_ms = now_ms() - tb;
    char flb[128]; uint32_t ffb;
    int nb = kq_drain(kqburst, 0.2, flb, sizeof flb, &ffb);
    int nb2 = kq_drain(kqburst, 0.1, (char[64]){0}, 64, &(uint32_t){0});
    double tb2 = now_ms();
    printf("{\"test\":\"burst_kqueue\",\"files_created\":%d,\"create_ms\":%.1f,\"events_first_drain\":%d,"
           "\"events_second_drain\":%d,\"flags\":\"%s\"}\n", N, create_ms, nb, nb2, flb);
    /* wait for FSEvents to catch up on the burst */
    fe_pump(3.0);
    int total_after_burst = g_nev;
    int created_seen = 0, dropped = 0, mustscan = 0;
    for (int i = 0; i < g_nev; i++) {
        if (g_ev[i].flags & kFSEventStreamEventFlagItemCreated) created_seen++;
        if (g_ev[i].flags & (kFSEventStreamEventFlagKernelDropped | kFSEventStreamEventFlagUserDropped)) dropped++;
        if (g_ev[i].flags & kFSEventStreamEventFlagMustScanSubDirs) mustscan++;
    }
    printf("{\"test\":\"burst_fsevents\",\"files_created\":%d,\"events_total\":%d,\"created_flags\":%d,"
           "\"dropped_flag_events\":%d,\"mustscan_events\":%d}\n", N, total_after_burst, created_seen, dropped, mustscan);
    /* dump the events that carry a drop / must-scan flag */
    for (int i = 0; i < g_nev && i < MAXEV; i++) {
        if (g_ev[i].flags & (kFSEventStreamEventFlagKernelDropped | kFSEventStreamEventFlagUserDropped | kFSEventStreamEventFlagMustScanSubDirs)) {
            char fjs[256]; flags_json(g_ev[i].flags, fjs, sizeof fjs);
            printf("{\"test\":\"burst_fsevents_dropped_event\",\"index\":%d,\"path\":\"%s\",\"flags\":\"%s\",\"event_id\":%llu,\"t_ms\":%.1f}\n",
                   i, g_ev[i].path, fjs, (unsigned long long)g_ev[i].id, g_ev[i].t_ms);
        }
    }
    if (g_nev > 0) printf("{\"test\":\"burst_fsevents_span\",\"first_id\":%llu,\"last_id\":%llu,\"events\":%d}\n",
                          (unsigned long long)g_ev[0].id, (unsigned long long)g_ev[g_nev-1].id, g_nev);
    /* one more FSEvents op after the burst, to test recovery */
    int before = g_nev;
    write_file(p3, "after");
    fe_wait_for_count(before + 1, 2.0); fe_pump(0.2);
    printf("{\"test\":\"fsevents_after_burst\",\"op\":\"create\",\"events\":%d,\"latency_ms\":%.2f}\n",
           g_nev - before, now_ms() - tb2);
    FSEventStreamStop(fe); FSEventStreamInvalidate(fe); FSEventStreamRelease(fe);
    return 0;
}
