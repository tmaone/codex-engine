/* P4 inotify probe for Linux: directory ops, in-place content write, utimes,
 * file warp across atomic replace, queue overflow, add_watch cost, watch limit.
 * Emits JSON lines. Build: cc -O2 -o p4_inotify p4_inotify.c
 * Usage: p4_inotify <ops|filewatch|overflow|cost|watchlimit|all> <basedir> [n]
 *        and for watchlimit: p4_inotify watchlimit <basedir> <max_watches_to_arm>
 */
#define _GNU_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/inotify.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static long now_us(void) {
  struct timespec ts;
  clock_gettime(CLOCK_MONOTONIC, &ts);
  return ts.tv_sec * 1000000L + ts.tv_nsec / 1000L;
}

static const char *evname(uint32_t m) {
  switch (m) {
  case IN_ACCESS: return "IN_ACCESS";
  case IN_MODIFY: return "IN_MODIFY";
  case IN_ATTRIB: return "IN_ATTRIB";
  case IN_CLOSE_WRITE: return "IN_CLOSE_WRITE";
  case IN_CLOSE_NOWRITE: return "IN_CLOSE_NOWRITE";
  case IN_OPEN: return "IN_OPEN";
  case IN_MOVED_FROM: return "IN_MOVED_FROM";
  case IN_MOVED_TO: return "IN_MOVED_TO";
  case IN_CREATE: return "IN_CREATE";
  case IN_DELETE: return "IN_DELETE";
  case IN_DELETE_SELF: return "IN_DELETE_SELF";
  case IN_MOVE_SELF: return "IN_MOVE_SELF";
  case IN_UNMOUNT: return "IN_UNMOUNT";
  case IN_Q_OVERFLOW: return "IN_Q_OVERFLOW";
  case IN_IGNORED: return "IN_IGNORED";
  case IN_ISDIR: return "IN_ISDIR";
  default: return "?";
  }
}

static void decode(uint32_t m, char *out, size_t n) {
  static const uint32_t bits[] = {IN_ACCESS, IN_MODIFY, IN_ATTRIB, IN_CLOSE_WRITE, IN_CLOSE_NOWRITE,
                                  IN_OPEN, IN_MOVED_FROM, IN_MOVED_TO, IN_CREATE, IN_DELETE,
                                  IN_DELETE_SELF, IN_MOVE_SELF, IN_UNMOUNT, IN_Q_OVERFLOW,
                                  IN_IGNORED, IN_ISDIR};
  out[0] = 0;
  uint32_t rest = m;
  for (unsigned i = 0; i < sizeof bits / sizeof bits[0]; i++) {
    if (m & bits[i]) {
      strncat(out, evname(bits[i]), n - strlen(out) - 2);
      strncat(out, "|", n - strlen(out) - 2);
      rest &= ~bits[i];
    }
  }
  if (rest) {
    char tmp[32];
    snprintf(tmp, sizeof tmp, "0x%x|", rest);
    strncat(out, tmp, n - strlen(out) - 2);
  }
  size_t l = strlen(out);
  if (l && out[l - 1] == '|') out[l - 1] = 0;
  if (!strlen(out)) strcpy(out, "0");
}

struct ev {
  uint32_t mask;
  uint32_t cookie;
  int wd;
  char name[64];
  long t_us;
};

/* Drain all pending events non-blocking. Returns number read, fills up to max. */
static int drain(int fd, struct ev *evs, int max, long *first_t, int *overflow) {
  int n = 0;
  char buf[65536] __attribute__((aligned(__alignof__(struct inotify_event))));
  for (;;) {
    ssize_t r = read(fd, buf, sizeof buf);
    if (r <= 0) break;
    char *p = buf;
    while (p < buf + r) {
      struct inotify_event *e = (struct inotify_event *)p;
      if (n < max) {
        evs[n].mask = e->mask;
        evs[n].cookie = e->cookie;
        evs[n].wd = e->wd;
        evs[n].name[0] = 0;
        if (e->len) {
          strncpy(evs[n].name, e->name, sizeof evs[n].name - 1);
          evs[n].name[sizeof evs[n].name - 1] = 0;
        }
        evs[n].t_us = now_us();
        if (e->mask & IN_Q_OVERFLOW) (*overflow)++;
      }
      n++;
      p += sizeof(struct inotify_event) + e->len;
    }
  }
  (void)first_t;
  return n;
}

static void print_ev(const char *phase, const char *op, struct ev *e, long op_start) {
  char d[256];
  decode(e->mask, d, sizeof d);
  printf("{\"probe\":\"inotify\",\"phase\":\"%s\",\"op\":\"%s\",\"wd\":%d,\"mask\":\"%s\",\"maskhex\":\"0x%x\","
         "\"cookie\":%u,\"name\":\"%s\",\"since_op_us\":%ld}\n",
         phase, op, e->wd, d, e->mask, e->cookie, e->name, e->t_us - op_start);
}

static void emit_phase(const char *phase, const char *op, int fd, long start, int *total) {
  struct ev evs[512];
  int ov = 0;
  int n = drain(fd, evs, 512, NULL, &ov);
  printf("{\"probe\":\"inotify\",\"phase\":\"%s\",\"op\":\"%s\",\"events\":%d,\"overflow_events\":%d}\n",
         phase, op, n, ov);
  for (int i = 0; i < n && i < 512; i++) print_ev(phase, op, &evs[i], start);
  *total += n;
}

static void wr(const char *path, const char *s, int flags) {
  int fd = open(path, flags, 0644);
  if (fd < 0) { perror(path); return; }
  size_t l = strlen(s);
  if (l && write(fd, s, l) != (ssize_t)l) perror("write");
  close(fd);
}

static void sysctl_line(const char *name, const char *path) {
  char b[64] = "";
  int fd = open(path, O_RDONLY);
  if (fd >= 0) { ssize_t r = read(fd, b, sizeof b - 1); if (r > 0) b[r] = 0; close(fd); }
  char *nl = strchr(b, '\n'); if (nl) *nl = 0;
  printf("{\"probe\":\"inotify\",\"sysctl\":\"%s\",\"value\":\"%s\"}\n", name, b);
}

static int phase_ops(const char *base) {
  char dir[256], p[512];
  snprintf(dir, sizeof dir, "%s/ops", base);
  mkdir(dir, 0755);
  int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
  if (fd < 0) { perror("inotify_init1"); return 1; }
  uint32_t mask = IN_CREATE | IN_DELETE | IN_MOVED_TO | IN_MOVED_FROM | IN_MODIFY | IN_ATTRIB |
                  IN_CLOSE_WRITE | IN_DELETE_SELF | IN_MOVE_SELF;
  int wd = inotify_add_watch(fd, dir, mask);
  printf("{\"probe\":\"inotify\",\"phase\":\"ops\",\"dir\":\"%s\",\"wd\":%d,\"watch_mask\":\"0x%x\"}\n", dir, wd, mask);

  long t; int total = 0, sink = 0;
  snprintf(p, sizeof p, "%s/f1", dir);
  t = now_us(); wr(p, "hello", O_CREAT | O_WRONLY | O_TRUNC); emit_phase("ops", "create_write_close", fd, t, &sink);
  t = now_us(); wr(p, " again", O_WRONLY | O_APPEND); emit_phase("ops", "inplace_append", fd, t, &sink);
  t = now_us();
  {
    int f = open(p, O_WRONLY);
    if (f >= 0) { if (pwrite(f, "HELLO", 5, 0) != 5) perror("pwrite"); close(f); }
  }
  emit_phase("ops", "inplace_pwrite_same_size", fd, t, &sink);
  t = now_us();
  {
    struct timespec ts[2] = {{1700000000, 0}, {1700000000, 0}};
    utimensat(AT_FDCWD, p, ts, 0);
  }
  emit_phase("ops", "utimes", fd, t, &sink);
  t = now_us();
  {
    char p2[512]; snprintf(p2, sizeof p2, "%s/f2", dir);
    rename(p, p2);
  }
  emit_phase("ops", "rename_f1_to_f2", fd, t, &sink);
  t = now_us();
  {
    char p2[512]; snprintf(p2, sizeof p2, "%s/f2", dir);
    unlink(p2);
  }
  emit_phase("ops", "unlink_f2", fd, t, &sink);
  /* rename a subdirectory created outside the watched ops? create+rmdir */
  t = now_us();
  {
    char p3[512]; snprintf(p3, sizeof p3, "%s/sub", dir);
    mkdir(p3, 0755);
  }
  emit_phase("ops", "mkdir", fd, t, &sink);
  t = now_us();
  {
    char p3[512]; snprintf(p3, sizeof p3, "%s/sub", dir);
    rmdir(p3);
  }
  emit_phase("ops", "rmdir", fd, t, &sink);
  close(fd);
  return 0;
}

static int phase_filewatch(const char *base) {
  char dir[256], p[512], p2[512], p3[512];
  snprintf(dir, sizeof dir, "%s/fw", base);
  mkdir(dir, 0755);
  snprintf(p, sizeof p, "%s/target", dir);
  wr(p, "v1", O_CREAT | O_WRONLY | O_TRUNC);
  int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
  uint32_t mask = IN_MODIFY | IN_ATTRIB | IN_CLOSE_WRITE | IN_DELETE_SELF | IN_MOVE_SELF;
  int wd = inotify_add_watch(fd, p, mask);
  printf("{\"probe\":\"inotify\",\"phase\":\"filewatch\",\"file\":\"%s\",\"wd\":%d,\"watch_mask\":\"0x%x\"}\n", p, wd, mask);
  int sink = 0;
  /* atomic replace: tmp -> target */
  snprintf(p2, sizeof p2, "%s/tmp", dir);
  snprintf(p3, sizeof p3, "%s/target", dir);
  wr(p2, "v2", O_CREAT | O_WRONLY | O_TRUNC);
  long t = now_us();
  rename(p2, p3);
  emit_phase("filewatch", "atomic_replace_tmp_over_target", fd, t, &sink);
  /* second replace: does the dead watch fire again? */
  snprintf(p2, sizeof p2, "%s/tmp2", dir);
  wr(p2, "v3", O_CREAT | O_WRONLY | O_TRUNC);
  t = now_us();
  rename(p2, p3);
  emit_phase("filewatch", "second_replace_after_watch_died", fd, t, &sink);
  t = now_us();
  unlink(p3);
  emit_phase("filewatch", "unlink_target", fd, t, &sink);
  close(fd);
  return 0;
}

static int phase_overflow(const char *base, int n) {
  char dir[256], p[512];
  snprintf(dir, sizeof dir, "%s/ovf", base);
  mkdir(dir, 0755);
  sysctl_line("fs.inotify.max_queued_events", "/proc/sys/fs/inotify/max_queued_events");
  sysctl_line("fs.inotify.max_user_watches", "/proc/sys/fs/inotify/max_user_watches");
  sysctl_line("fs.inotify.max_user_instances", "/proc/sys/fs/inotify/max_user_instances");
  int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
  uint32_t mask = IN_CREATE | IN_MODIFY | IN_CLOSE_WRITE | IN_DELETE | IN_MOVED_FROM | IN_MOVED_TO;
  int wd = inotify_add_watch(fd, dir, mask);
  printf("{\"probe\":\"inotify\",\"phase\":\"overflow\",\"n\":%d,\"wd\":%d,\"watch_mask\":\"0x%x\"}\n", n, wd, mask);
  long t0 = now_us();
  for (int i = 0; i < n; i++) {
    snprintf(p, sizeof p, "%s/f%05d", dir, i);
    int f = open(p, O_CREAT | O_WRONLY | O_EXCL, 0644);
    if (f < 0) { perror("open ovf"); break; }
    if (write(f, "abcd", 4) != 4) perror("write ovf");
    close(f);
  }
  long create_us = now_us() - t0;
  /* count events and any overflow without storing all */
  int total = 0, overflow = 0, named = 0, ovf_wd = 999, ovf_first = 0;
  uint32_t firstmask = 0, lastmask = 0;
  char buf[65536] __attribute__((aligned(__alignof__(struct inotify_event))));
  for (;;) {
    ssize_t r = read(fd, buf, sizeof buf);
    if (r <= 0) break;
    char *q = buf;
    while (q < buf + r) {
      struct inotify_event *e = (struct inotify_event *)q;
      if (total == 0) firstmask = e->mask;
      lastmask = e->mask;
      if (e->mask & IN_Q_OVERFLOW) {
        overflow++;
        ovf_wd = e->wd;
        ovf_first = e->len;
      }
      if (e->len && e->name[0]) named++;
      total++;
      q += sizeof(struct inotify_event) + e->len;
    }
  }
  printf("{\"probe\":\"inotify\",\"phase\":\"overflow\",\"n\":%d,\"create_us\":%ld,\"events_read\":%d,"
         "\"named_events\":%d,\"overflow_events\":%d,\"overflow_wd\":%d,\"overflow_name_len\":%d,"
         "\"first_mask\":\"0x%x\",\"last_mask\":\"0x%x\"}\n",
         n, create_us, total, named, overflow, ovf_wd, ovf_first, firstmask, lastmask);
  close(fd);
  return 0;
}

static int phase_cost(const char *base, int n) {
  char dir[512];
  snprintf(dir, sizeof dir, "%s/cost", base);
  mkdir(dir, 0755);
  long *ns = calloc(n, sizeof(long));
  int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
  int armed = 0;
  long t0 = now_us();
  for (int i = 0; i < n; i++) {
    snprintf(dir, sizeof dir, "%s/cost/d%05d", base, i);
    if (mkdir(dir, 0755) != 0 && errno != EEXIST) { perror("mkdir cost"); break; }
    long a = now_us();
    int wd = inotify_add_watch(fd, dir, IN_CREATE | IN_DELETE | IN_MODIFY);
    long b = now_us();
    if (wd < 0) { perror("add_watch cost"); break; }
    ns[armed++] = b - a;
  }
  long total = now_us() - t0;
  printf("{\"probe\":\"inotify\",\"phase\":\"cost\",\"n\":%d,\"armed\":%d,\"loop_us\":%ld,\"mean_add_watch_us\":%.3f}\n",
         n, armed, total, armed ? (double)total / armed : 0.0);
  for (int i = 0; i < armed; i++)
    printf("{\"probe\":\"inotify\",\"phase\":\"cost\",\"i\":%d,\"add_watch_us\":%ld}\n", i, ns[i]);
  close(fd);
  return 0;
}

static int phase_watchlimit(const char *base, int n) {
  char dir[512];
  int fd = inotify_init1(IN_NONBLOCK | IN_CLOEXEC);
  if (fd < 0) { perror("inotify_init1"); return 1; }
  for (int i = 0; i < n; i++) {
    snprintf(dir, sizeof dir, "%s/d%06d", base, i);
    if (mkdir(dir, 0755) != 0 && errno != EEXIST) { perror("mkdir wl"); break; }
    errno = 0;
    int wd = inotify_add_watch(fd, dir, IN_CREATE);
    if (wd < 0) {
      printf("{\"probe\":\"inotify\",\"phase\":\"watchlimit\",\"armed\":%d,\"fail_at\":%d,\"errno\":%d,\"err\":\"%s\"}\n",
             i, i, errno, strerror(errno));
      close(fd);
      return 0;
    }
  }
  printf("{\"probe\":\"inotify\",\"phase\":\"watchlimit\",\"armed\":%d,\"fail_at\":-1,\"errno\":0,\"err\":\"OK\"}\n", n);
  close(fd);
  return 0;
}

int main(int argc, char **argv) {
  const char *mode = argc > 1 ? argv[1] : "all";
  const char *base = argc > 2 ? argv[2] : "/tmp/p4-inotify";
  int n = argc > 3 ? atoi(argv[3]) : 5000;
  mkdir(base, 0755);
  if (!strcmp(mode, "ops") || !strcmp(mode, "all")) phase_ops(base);
  if (!strcmp(mode, "filewatch") || !strcmp(mode, "all")) phase_filewatch(base);
  if (!strcmp(mode, "overflow") || !strcmp(mode, "all")) phase_overflow(base, n);
  if (!strcmp(mode, "cost") || !strcmp(mode, "all")) phase_cost(base, n > 5000 ? 1000 : 1000);
  if (!strcmp(mode, "watchlimit")) phase_watchlimit(base, n);
  return 0;
}
