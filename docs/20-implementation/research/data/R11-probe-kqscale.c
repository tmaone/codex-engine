/* R11 kqueue per-file watch scaling: macOS 27.3.1.
 * Creates N files, opens each, registers EVFILT_VNODE (NOTE_WRITE|NOTE_DELETE|NOTE_RENAME|NOTE_EXTEND|NOTE_ATTRIB).
 * Reports: time to arm, fds held, registrations that failed, and a sample of errno.
 * Also reports kern.maxfilesperproc / RLIMIT_NOFILE.  Build: clang -O2 -o r11_kqscale r11_kqscale.c
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <time.h>
#include <sys/event.h>
#include <sys/stat.h>
#include <sys/resource.h>
#include <sys/sysctl.h>

static double now_ms(void) { struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts); return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6; }

int main(int argc, char **argv) {
    const char *base = argc > 1 ? argv[1] : ".";
    int N = argc > 2 ? atoi(argv[2]) : 5000;
    char dir[512]; snprintf(dir, sizeof dir, "%s/kq", base);
    mkdir(dir, 0755);
    struct rlimit rl; getrlimit(RLIMIT_NOFILE, &rl);
    int mfp = 0; size_t sz = sizeof mfp; sysctlbyname("kern.maxfilesperproc", &mfp, &sz, NULL, 0);
    printf("{\"probe\":\"R11-kqscale\",\"date\":\"2026-12-22\",\"N\":%d,\"rlimit_nofile_cur\":%llu,\"rlimit_nofile_max\":%llu,\"kern.maxfilesperproc\":%d}\n",
           N, (unsigned long long)rl.rlim_cur, (unsigned long long)rl.rlim_max, mfp);
    int kq = kqueue();
    double t = now_ms();
    int armed = 0, opened = 0, fail_open = 0, fail_kev = 0, first_errno_ev = 0;
    for (int i = 0; i < N; i++) {
        char p[600]; snprintf(p, sizeof p, "%s/s%05d", dir, i);
        int fd = open(p, O_RDONLY | O_CREAT, 0644);
        if (fd < 0) { fail_open++; if (!first_errno_ev) first_errno_ev = errno; continue; }
        opened++;
        struct kevent ke; EV_SET(&ke, fd, EVFILT_VNODE, EV_ADD | EV_CLEAR | EV_ENABLE,
                                 NOTE_WRITE | NOTE_DELETE | NOTE_RENAME | NOTE_EXTEND | NOTE_ATTRIB | NOTE_LINK, 0, NULL);
        if (kevent(kq, &ke, 1, NULL, 0, NULL) != 0) { fail_kev++; if (!first_errno_ev) first_errno_ev = errno; }
        else armed++;
    }
    double arm_ms = now_ms() - t;
    printf("{\"op\":\"arm\",\"opened\":%d,\"armed\":%d,\"fail_open\":%d,\"fail_kevent\":%d,\"first_errno\":%d,\"first_errno_name\":\"%s\",\"total_ms\":%.1f,\"per_fd_us\":%.2f}\n",
           opened, armed, fail_open, fail_kev, first_errno_ev, first_errno_ev ? strerror(first_errno_ev) : "ok",
           arm_ms, armed ? arm_ms * 1000.0 / armed : 0);
    /* modify one file and time event delivery for that fd */
    if (armed > 0) {
        char p[600]; snprintf(p, sizeof p, "%s/s00000", dir);
        struct kevent pre[8]; struct timespec ts0 = {0, 0};
        int npre = kevent(kq, NULL, 0, pre, 8, &ts0);
        double t2 = now_ms();
        int fd = open(p, O_WRONLY | O_APPEND); write(fd, "x", 1); close(fd);
        struct kevent out[8]; struct timespec ts = {0, 500 * 1000 * 1000};
        int n = kevent(kq, NULL, 0, out, 8, &ts);
        printf("{\"op\":\"one_modify_event\",\"pre_events\":%d,\"events\":%d,\"latency_ms\":%.2f,\"ident_is_first_fd\":%s}\n",
               npre, n, now_ms() - t2, (n > 0 && (int)out[0].ident > 0) ? "yes" : "n/a");
    }
    return 0;
}
