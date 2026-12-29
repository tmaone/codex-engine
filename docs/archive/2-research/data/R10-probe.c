// R10 probe — write-gate durability measurements on macOS/APFS.
// Build: clang -O2 -Wall -o R10-probe R10-probe.c
// Run:   ./R10-probe <scratch-dir>   (JSON on stdout)
//
// Tests: (A) fsync vs F_FULLFSYNC vs F_BARRIERFSYNC latency distributions for
// 4 KiB / 64 KiB / 1 MiB writes, (B) directory sync, (C) clonefile(2) CoW
// behaviour, (D) O_EXCL temp + renameat atomicity incl. flock-on-replaced-inode,
// (E) flock vs fcntl lock behaviour in-process and across fork.

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/clonefile.h>
#include <sys/file.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/time.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <libgen.h>

#ifndef F_FULLFSYNC
#define F_FULLFSYNC 51
#endif
#ifndef F_BARRIERFSYNC
#define F_BARRIERFSYNC 85
#endif

#define NITER 250

static char g_dir[1024];

static long long now_us(void) {
  struct timespec ts;
  clock_gettime(CLOCK_MONOTONIC, &ts);
  return (long long)ts.tv_sec * 1000000LL + ts.tv_nsec / 1000LL;
}

static int cmp_ll(const void *a, const void *b) {
  long long x = *(const long long *)a, y = *(const long long *)b;
  return (x > y) - (x < y);
}

typedef struct {
  long long n;
  long long p50, p90, p99, pmin, pmax, mean;
  int ok;
  int err_ret;
  char err_names[256];
} dist_t;

static void summarize(long long *v, int n, dist_t *d) {
  long long *s = malloc(sizeof(long long) * n);
  memcpy(s, v, sizeof(long long) * n);
  qsort(s, n, sizeof(long long), cmp_ll);
  long long sum = 0;
  for (int i = 0; i < n; i++) sum += s[i];
  d->n = n;
  d->pmin = s[0];
  d->pmax = s[n - 1];
  d->p50 = s[(int)(n * 0.50)];
  d->p90 = s[(int)(n * 0.90)];
  d->p99 = s[(int)(n * 0.99)];
  d->mean = sum / n;
  free(s);
}

static const char *errname(int e) {
  switch (e) {
    case 0: return "OK";
    case EOPNOTSUPP: return "EOPNOTSUPP";
    case ENOTSUP: return "ENOTSUP";
    case EINVAL: return "EINVAL";
    case ENOTTY: return "ENOTTY";
    case EIO: return "EIO";
    case EBADF: return "EBADF";
    case EEXIST: return "EEXIST";
    case EAGAIN: return "EAGAIN/EWOULDBLOCK";
    case EDEADLK: return "EDEADLK";
    case EBUSY: return "EBUSY";
    case ENOENT: return "ENOENT";
    default: return "OTHER";
  }
}

// which: 0=fsync, 1=F_FULLFSYNC, 2=F_BARRIERFSYNC
static int do_sync(int fd, int which) {
  if (which == 0) return fsync(fd);
  return fcntl(fd, which == 1 ? F_FULLFSYNC : F_BARRIERFSYNC);
}

static void run_sync_case(const char *label, int size, int which, FILE *out,
                          const char *tag) {
  static long long lat[NITER];
  int errs = 0, first_err = 0, last_err = 0;
  int ok_count = 0;
  for (int i = 0; i < NITER; i++) {
    char p[1200];
    snprintf(p, sizeof p, "%s/tmp_%s_%d_%d.dat", g_dir, tag, size, which);
    unlink(p);
    int fd = open(p, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
    if (fd < 0) { perror("open"); exit(2); }
    char *buf = malloc(size);
    memset(buf, 'A' + (i % 26), size);
    ssize_t w = write(fd, buf, size);
    if (w != size) { perror("write"); exit(2); }
    free(buf);
    long long t0 = now_us();
    int r = do_sync(fd, which);
    int e = errno;
    long long t1 = now_us();
    if (r != 0) { errs++; if (!first_err) first_err = e; last_err = e; }
    else ok_count++;
    lat[i] = t1 - t0;
    close(fd);
    unlink(p);
  }
  dist_t d;
  memset(&d, 0, sizeof d);
  summarize(lat, NITER, &d);
  printf("{\"case\":\"%s\",\"size\":%d,\"n\":%d,\"ok\":%d,\"fail\":%d,"
         "\"p50_us\":%lld,\"p90_us\":%lld,\"p99_us\":%lld,\"min_us\":%lld,"
         "\"max_us\":%lld,\"mean_us\":%lld,\"first_errno\":\"%s\",\"last_errno\":\"%s\"}%s\n",
         label, size, NITER, ok_count, errs, d.p50, d.p90, d.p99, d.pmin, d.pmax,
         d.mean, errname(first_err), errname(last_err),
         out ? "" : "");
  fprintf(stderr, "  %s size=%d n=%d ok=%d fail=%d p50=%lld p90=%lld p99=%lld max=%lld firsterr=%s\n",
          label, size, NITER, ok_count, errs, d.p50, d.p90, d.p99, d.pmax, errname(first_err));
}

// total write+sync latency and write-only (no sync) baseline
static void run_write_case(const char *label, int size, int which, FILE *out) {
  static long long lat[NITER];
  for (int i = 0; i < NITER; i++) {
    char p[1200];
    snprintf(p, sizeof p, "%s/tmp_w_%d_%d.dat", g_dir, size, which);
    unlink(p);
    int fd = open(p, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
    if (fd < 0) { perror("open"); exit(2); }
    char *buf = malloc(size);
    memset(buf, 'a' + (i % 26), size);
    long long t0 = now_us();
    ssize_t w = write(fd, buf, size);
    if (w != size) { perror("write"); exit(2); }
    if (which >= 0) {
      int r = do_sync(fd, which);
      if (r != 0) { fprintf(stderr, "sync failed in write case: %d\n", errno); }
    }
    close(fd);
    long long t1 = now_us();
    lat[i] = t1 - t0;
    free(buf);
    unlink(p);
  }
  dist_t d;
  memset(&d, 0, sizeof d);
  summarize(lat, NITER, &d);
  printf("{\"case\":\"%s\",\"size\":%d,\"n\":%d,\"p50_us\":%lld,\"p90_us\":%lld,"
         "\"p99_us\":%lld,\"min_us\":%lld,\"max_us\":%lld,\"mean_us\":%lld}\n",
         label, size, NITER, d.p50, d.p90, d.p99, d.pmin, d.pmax, d.mean);
  fprintf(stderr, "  %s size=%d p50=%lld p90=%lld p99=%lld max=%lld\n", label, size, d.p50, d.p90, d.p99, d.pmax);
  (void)out;
}

static void run_dir_case(int which, const char *label) {
  static long long lat[NITER];
  int errs = 0, first_err = 0;
  for (int i = 0; i < NITER; i++) {
    char p[1200], q[1200];
    snprintf(p, sizeof p, "%s/tmp_dir_%d.dat", g_dir, i);
    snprintf(q, sizeof q, "%s/tmp_dir_ren_%d.dat", g_dir, i);
    int fd = open(p, O_WRONLY | O_CREAT | O_EXCL, 0600);
    if (fd < 0) { perror("open"); exit(2); }
    if (write(fd, "x", 1) != 1) { perror("write"); exit(2); }
    close(fd);
    unlink(q);
    if (rename(p, q) != 0) { perror("rename"); exit(2); }
    int dfd = open(g_dir, O_RDONLY | O_DIRECTORY);
    long long t0 = now_us();
    int r = do_sync(dfd, which);
    int e = errno;
    long long t1 = now_us();
    if (r != 0) { errs++; if (!first_err) first_err = e; }
    lat[i] = t1 - t0;
    close(dfd);
    unlink(q);
  }
  dist_t d;
  memset(&d, 0, sizeof d);
  summarize(lat, NITER, &d);
  printf("{\"case\":\"%s\",\"n\":%d,\"fail\":%d,\"p50_us\":%lld,\"p90_us\":%lld,"
         "\"p99_us\":%lld,\"min_us\":%lld,\"max_us\":%lld,\"mean_us\":%lld,\"first_errno\":\"%s\"}\n",
         label, NITER, errs, d.p50, d.p90, d.p99, d.pmin, d.pmax, d.mean, errname(first_err));
  fprintf(stderr, "  %s n=%d fail=%d p50=%lld p90=%lld p99=%lld max=%lld err=%s\n", label, NITER, errs,
          d.p50, d.p90, d.p99, d.pmax, errname(first_err));
}

static unsigned long long fnv1a(const unsigned char *b, size_t n) {
  unsigned long long h = 1469598103934665603ULL;
  for (size_t i = 0; i < n; i++) { h ^= b[i]; h *= 1099511628211ULL; }
  return h;
}

static void clonefile_test(void) {
  char src[1200], dst[1200], cp[1200];
  snprintf(src, sizeof src, "%s/clone_src.bin", g_dir);
  snprintf(dst, sizeof dst, "%s/clone_dst.bin", g_dir);
  snprintf(cp, sizeof cp, "%s/clone_cp.bin", g_dir);
  unlink(src); unlink(dst); unlink(cp);

  int fd = open(src, O_RDWR | O_CREAT | O_EXCL, 0600);
  if (fd < 0) { perror("clone src open"); exit(2); }
  char *blk = malloc(1 << 20);
  for (int i = 0; i < 64; i++) {
    memset(blk, (char)(i * 7 + 3), 1 << 20);
    if (write(fd, blk, 1 << 20) != (1 << 20)) { perror("write"); exit(2); }
  }
  if (fsync(fd) != 0) perror("fsync src");
  close(fd);

  struct stat s1, s2, s3;
  struct statvfs v_before, v_after, v_after_cp;
  stat(src, &s1);
  statvfs(g_dir, &v_before);

  int r = clonefile(src, dst, 0);
  int clone_errno = r == 0 ? 0 : errno;
  statvfs(g_dir, &v_after);
  int clone2 = -2;
  if (r == 0) { clone2 = clonefile(src, dst, 0); } // expect EEXIST
  int clone2_errno = clone2 == -2 ? 0 : (clone2 == 0 ? 0 : errno);

  int stat_ok = (r == 0) ? stat(dst, &s2) : -1;

  // CoW separation: overwrite first MiB of dst, check src hash unchanged
  unsigned long long h_src_before = 0, h_src_after = 0, h_dst_after = 0;
  {
    int f = open(src, O_RDONLY);
    for (int i = 0; i < 64; i++) {
      if (read(f, blk, 1 << 20) != (1 << 20)) { perror("read"); exit(2); }
      h_src_before ^= fnv1a((unsigned char *)blk, 1 << 20);
    }
    close(f);
  }
  int cow_sep = -1;
  if (r == 0) {
    int f = open(dst, O_RDWR);
    memset(blk, 0x5A, 1 << 20);
    if (pwrite(f, blk, 1 << 20, 0) != (1 << 20)) { perror("pwrite dst"); exit(2); }
    fsync(f);
    close(f);
    f = open(src, O_RDONLY);
    h_src_after = 0;
    for (int i = 0; i < 64; i++) {
      if (read(f, blk, 1 << 20) != (1 << 20)) { perror("read"); exit(2); }
      h_src_after ^= fnv1a((unsigned char *)blk, 1 << 20);
    }
    close(f);
    f = open(dst, O_RDONLY);
    h_dst_after = 0;
    for (int i = 0; i < 64; i++) {
      if (read(f, blk, 1 << 20) != (1 << 20)) { perror("read"); exit(2); }
      h_dst_after ^= fnv1a((unsigned char *)blk, 1 << 20);
    }
    close(f);
    cow_sep = (h_src_before == h_src_after) ? 1 : 0;
  }
  statvfs(g_dir, &v_after_cp);
  stat(cp, &s3);
  (void)stat_ok;

  // `cp -c` via shell
  char cmd[2400];
  snprintf(cmd, sizeof cmd, "/bin/cp -c '%s' '%s' 2>&1", src, cp);
  FILE *p = popen(cmd, "r");
  char cpres[256] = "";
  if (p) { fgets(cpres, sizeof cpres, p); pclose(p); }
  int cpstat = stat(cp, &s3);

  long long bsize = v_before.f_bsize;
  printf("{\"case\":\"clonefile_64MiB\",\"clone_rc\":%d,\"clone_errno\":\"%s\","
         "\"clone_again_rc\":%d,\"clone_again_errno\":\"%s\","
         "\"src_size\":%lld,\"src_blocks\":%lld,\"dst_size\":%lld,\"dst_blocks\":%lld,"
         "\"src_inode\":%llu,\"dst_inode\":%llu,"
         "\"free_blocks_before\":%llu,\"free_blocks_after\":%llu,\"free_blocks_delta\":%lld,"
         "\"free_bytes_delta\":%lld,\"bsize\":%lld,"
         "\"cow_src_unchanged_after_dst_overwrite\":%d,"
         "\"src_hash_before\":%llu,\"src_hash_after\":%llu,\"dst_hash_after\":%llu,"
         "\"cp_c_rc\":%d,\"cp_c_stat\":%d,\"cp_c_output\":\"%s\",\"cp_c_blocks\":%lld}\n",
         r, errname(clone_errno), clone2, errname(clone2_errno),
         (long long)s1.st_size, (long long)s1.st_blocks,
         r == 0 ? (long long)s2.st_size : -1LL, r == 0 ? (long long)s2.st_blocks : -1LL,
         (unsigned long long)s1.st_ino, r == 0 ? (unsigned long long)s2.st_ino : 0ULL,
         (unsigned long long)v_before.f_bfree, (unsigned long long)v_after.f_bfree,
         (long long)v_after.f_bfree - (long long)v_before.f_bfree,
         ((long long)v_after.f_bfree - (long long)v_before.f_bfree) * bsize, bsize,
         cow_sep, h_src_before, h_src_after, h_dst_after, cpstat == 0 ? 0 : -1, cpstat,
         cpres, cpstat == 0 ? (long long)s3.st_blocks : -1LL);
  fprintf(stderr, "  clonefile rc=%d errno=%d delta_blocks=%lld cow=%d cp-c=%d\n", r, clone_errno,
          (long long)v_after.f_bfree - (long long)v_before.f_bfree, cow_sep, cpstat);
  unlink(src); unlink(dst); unlink(cp);
  free(blk);
}


static void clone_latency_test(void) {
  int sizes[2] = {1 << 20, 64 << 20};
  const int REPS[2] = {30, 15};
  for (int si = 0; si < 2; si++) {
    int sz = sizes[si];
    char src[1200], dst[1200];
    snprintf(src, sizeof src, "%s/clat_src_%d.bin", g_dir, sz);
    snprintf(dst, sizeof dst, "%s/clat_dst_%d.bin", g_dir, sz);
    unlink(src); unlink(dst);
    int fd = open(src, O_RDWR | O_CREAT | O_EXCL, 0600);
    char *blk = malloc(1 << 20);
    memset(blk, 0x33, 1 << 20);
    for (int off = 0; off < sz; off += (1 << 20)) {
      ssize_t want = sz - off < (1 << 20) ? sz - off : (1 << 20);
      if (write(fd, blk, want) != want) { perror("write"); exit(2); }
    }
    fsync(fd); close(fd);
    long long cl[64];
    for (int i = 0; i < REPS[si]; i++) {
      unlink(dst);
      long long t0 = now_us();
      int r = clonefile(src, dst, 0);
      long long t1 = now_us();
      if (r != 0) { fprintf(stderr, "clonefile lat failed %d\n", errno); }
      cl[i] = t1 - t0;
    }
    dist_t d; memset(&d, 0, sizeof d);
    summarize(cl, REPS[si], &d);
    // full copy baseline (read/write 1MiB buffer), fewer reps for 64MiB
    int creps = sz > (1 << 24) ? 5 : 15;
    long long cp[64];
    for (int i = 0; i < creps; i++) {
      unlink(dst);
      int in = open(src, O_RDONLY);
      int out = open(dst, O_WRONLY | O_CREAT | O_EXCL, 0600);
      long long t0 = now_us();
      for (int off = 0; off < sz; off += (1 << 20)) {
        ssize_t want = sz - off < (1 << 20) ? sz - off : (1 << 20);
        if (read(in, blk, want) != want) { perror("read"); exit(2); }
        if (write(out, blk, want) != want) { perror("write"); exit(2); }
      }
      close(in); close(out);
      long long t1 = now_us();
      cp[i] = t1 - t0;
    }
    dist_t dcp; memset(&dcp, 0, sizeof dcp);
    summarize(cp, creps, &dcp);
    printf("{\"case\":\"clonefile_latency\",\"size\":%d,\"reps\":%d,\"clone_p50_us\":%lld,"
           "\"clone_p90_us\":%lld,\"clone_max_us\":%lld,\"fullcopy_reps\":%d,\"fullcopy_p50_us\":%lld,"
           "\"fullcopy_min_us\":%lld,\"speedup_p50\":%.1f}\n",
           sz, REPS[si], d.p50, d.p90, d.pmax, creps, dcp.p50, dcp.pmin,
           dcp.p50 > 0 ? (double)dcp.p50 / (double)(d.p50 > 0 ? d.p50 : 1) : 0.0);
    fprintf(stderr, "  clone latency sz=%d clone_p50=%lld copy_p50=%lld\n", sz, d.p50, dcp.p50);
    unlink(src); unlink(dst); free(blk);
  }
}


// Measure the §24.5 step 5-7 durability ordering end-to-end:
// write temp -> sync(temp) -> renameat -> sync(parent dir), plus post-read verify.
static void commit_sequence_test(int size, const char *label, int file_mode, int dir_mode) {
  static long long lat[NITER];
  int errs = 0;
  for (int i = 0; i < NITER; i++) {
    char tmp[1200], tgt[1200];
    snprintf(tmp, sizeof tmp, "%s/seq_tmp_%d.dat", g_dir, size);
    snprintf(tgt, sizeof tgt, "%s/seq_target_%d.dat", g_dir, size);
    long long t0 = now_us();
    int dfd = open(g_dir, O_RDONLY | O_DIRECTORY);
    if (dfd < 0) { perror("open dir"); exit(2); }
    char tname[64];
    snprintf(tname, sizeof tname, "seq_tmp_%d.dat", size);
    unlink(tmp);
    int tfd = openat(dfd, tname, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
    if (tfd < 0) { perror("openat tmp"); exit(2); }
    char *buf = malloc(size);
    memset(buf, 0x41 + (i % 26), size);
    if (write(tfd, buf, size) != size) { perror("write"); exit(2); }
    free(buf);
    if (do_sync(tfd, file_mode) != 0) errs++;
    close(tfd);
    char tname2[64];
    snprintf(tname2, sizeof tname2, "seq_target_%d.dat", size);
    if (renameat(dfd, tname, dfd, tname2) != 0) { perror("renameat"); exit(2); }
    if (do_sync(dfd, dir_mode) != 0) errs++;
    close(dfd);
    long long t1 = now_us();
    lat[i] = t1 - t0;
  }
  dist_t d; memset(&d, 0, sizeof d);
  summarize(lat, NITER, &d);
  printf("{\"case\":\"%s\",\"size\":%d,\"n\":%d,\"fail\":%d,\"p50_us\":%lld,\"p90_us\":%lld,"
         "\"p99_us\":%lld,\"min_us\":%lld,\"max_us\":%lld,\"mean_us\":%lld,\"p50_ms\":%.2f,\"p99_ms\":%.2f}\n",
         label, size, NITER, errs, d.p50, d.p90, d.p99, d.pmin, d.pmax, d.mean,
         d.p50 / 1000.0, d.p99 / 1000.0);
  fprintf(stderr, "  commit %s size=%d p50=%lldus p99=%lldus fail=%d\n", label, size, d.p50, d.p99, errs);
  char tgt2[1200];
  snprintf(tgt2, sizeof tgt2, "%s/seq_target_%d.dat", g_dir, size);
  unlink(tgt2);
}

static void rename_atomicity_test(void) {
  char target[1200], tmp[1200];
  snprintf(target, sizeof target, "%s/ren_target.conf", g_dir);
  snprintf(tmp, sizeof tmp, "%s/ren_tmp.conf", g_dir);
  unlink(target); unlink(tmp);
  int fd = open(target, O_WRONLY | O_CREAT | O_EXCL, 0600);
  if (write(fd, "old=1\n", 6) != 6) { perror("write"); exit(2); }
  close(fd);
  struct stat st_old;
  stat(target, &st_old);

  // O_EXCL: second create must fail EEXIST
  int tfd = open(tmp, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
  int excl_errno = 0;
  int dupfd = open(tmp, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
  if (dupfd < 0) excl_errno = errno; else close(dupfd);
  if (write(tfd, "new=2\n", 6) != 6) { perror("write"); exit(2); }
  int fs = fcntl(tfd, F_BARRIERFSYNC);
  int fse = fs == 0 ? 0 : errno;
  close(tfd);
  int dfd = open(g_dir, O_RDONLY | O_DIRECTORY);
  int rr = renameat(dfd, "ren_tmp.conf", dfd, "ren_target.conf");
  int rre = errno;
  int dfs = fcntl(dfd, F_FULLFSYNC);
  int dfse = dfs == 0 ? 0 : errno;
  close(dfd);
  struct stat st_new;
  stat(target, &st_new);
  char buf[64] = {0};
  int rfd = open(target, O_RDONLY);
  ssize_t n = read(rfd, buf, sizeof buf - 1);
  close(rfd);

  // flock held on the OLD inode before rename: does a fresh open of path see it?
  char lpath[1200];
  snprintf(lpath, sizeof lpath, "%s/ren_lock.conf", g_dir);
  unlink(lpath);
  int lfd = open(lpath, O_RDWR | O_CREAT | O_EXCL, 0600);
  if (write(lfd, "a\n", 2) != 2) { perror("write"); exit(2); }
  int lk = flock(lfd, LOCK_EX | LOCK_NB); (void)lk;
  char tmp2[1200];
  snprintf(tmp2, sizeof tmp2, "%s/ren_lock.tmp", g_dir);
  unlink(tmp2);
  int t2 = open(tmp2, O_RDWR | O_CREAT | O_EXCL, 0600);
  if (write(t2, "b\n", 2) != 2) { perror("write"); exit(2); }
  close(t2);
  rename(tmp2, lpath);
  int nfd = open(lpath, O_RDWR);
  int nlk = flock(nfd, LOCK_EX | LOCK_NB); // expect success: lock was on old inode
  int nlke = nlk == 0 ? 0 : errno;
  (void)nlke;
  close(nfd);
  close(lfd);
  unlink(lpath);

  printf("{\"case\":\"rename_atomicity\",\"o_excl_second_errno\":\"%s\","
         "\"barrierfsync_on_tmp_rc\":%d,\"barrierfsync_errno\":\"%s\","
         "\"renameat_rc\":%d,\"renameat_errno\":\"%s\",\"dir_fullfsync_rc\":%d,\"dir_fullfsync_errno\":\"%s\","
         "\"old_ino\":%llu,\"new_ino\":%llu,\"ino_changed\":%d,"
         "\"new_size\":%lld,\"read_back\":\"%.*s\",\"nlink_new\":%d,"
         "\"flock_on_old_inode_blocks_new_path_open\":%d,\"flock_new_path_rc\":%d,"
         "\"flock_new_path_errno\":\"%s\"}\n",
         errname(excl_errno), fs, errname(fse), rr, errname(rre), dfs, errname(dfse),
         (unsigned long long)st_old.st_ino, (unsigned long long)st_new.st_ino,
         st_old.st_ino != st_new.st_ino ? 1 : 0, (long long)st_new.st_size,
         (int)(n > 0 ? n : 0), buf, (int)st_new.st_nlink,
         nlk == 0 ? 0 : 1, nlk, errname(nlke));
  fprintf(stderr, "  rename: o_excl=%s barrier_rc=%d rename_rc=%d ino_changed=%d newpath_flock_rc=%d\n",
          errname(excl_errno), fs, rr, st_old.st_ino != st_new.st_ino, nlk);
  unlink(target);
}

static void lock_tests(void) {
  char p[1200];
  snprintf(p, sizeof p, "%s/lock_test.lock", g_dir);
  unlink(p);
  int fd1 = open(p, O_RDWR | O_CREAT, 0600);
  int fd2 = open(p, O_RDWR, 0);
  struct flock fl = {0};
  fl.l_type = F_WRLCK; fl.l_whence = SEEK_SET; fl.l_start = 0; fl.l_len = 0;

  // 1. flock: same process, second open() of the same file
  int a = flock(fd1, LOCK_EX | LOCK_NB);
  errno = 0;
  int b = flock(fd2, LOCK_EX | LOCK_NB);
  int flock_same_proc_errno = (a == 0 && b == 0) ? 0 : errno;
  if (b == 0) flock(fd2, LOCK_UN);
  flock(fd1, LOCK_UN);

  // 2. fcntl: same process, second open()
  int c = fcntl(fd1, F_SETLK, &fl);
  errno = 0;
  int d = fcntl(fd2, F_SETLK, &fl);
  int fcntl_same_proc_errno = (d == 0) ? 0 : errno;
  close(fd1); close(fd2); // drop all fcntl locks on this file

  // 3. flock across processes
  int to_child[2], from_child[2];
  if (pipe(to_child) || pipe(from_child)) { perror("pipe"); exit(2); }
  int lf = open(p, O_RDWR);
  flock(lf, LOCK_EX | LOCK_NB);
  pid_t pid = fork();
  if (pid == 0) {
    int cf = open(p, O_RDWR);
    errno = 0;
    int r = flock(cf, LOCK_EX | LOCK_NB);
    int er = (r == 0) ? 0 : errno;
    if (write(from_child[1], &er, sizeof er) != sizeof er) _exit(3);
    _exit(0);
  }
  int child_flock_err = -2;
  if (read(from_child[0], &child_flock_err, sizeof child_flock_err) != sizeof child_flock_err) child_flock_err = -2;
  waitpid(pid, NULL, 0);
  flock(lf, LOCK_UN);
  close(lf);

  // 4. fcntl across processes, plus: does closing an UNRELATED fd to the same
  //    file in the locking process release the lock (POSIX vs BSD semantics)?
  int lfd_a = open(p, O_RDWR);
  int lfd_b = open(p, O_RDWR);
  fcntl(lfd_a, F_SETLK, &fl);
  pid_t pid2 = fork();
  if (pid2 == 0) {
    int cf = open(p, O_RDWR);
    char go;
    int r1 = -1, e1 = 0, r2 = -1, e2 = 0;
    // wait for go-a
    if (read(to_child[0], &go, 1) != 1) _exit(4);
    struct flock cf_fl = {0};
    cf_fl.l_type = F_WRLCK; cf_fl.l_whence = SEEK_SET; cf_fl.l_start = 0; cf_fl.l_len = 0;
    errno = 0; r1 = fcntl(cf, F_SETLK, &cf_fl); e1 = (r1 == 0) ? 0 : errno;
    if (write(from_child[1], &e1, sizeof e1) != sizeof e1) _exit(3);
    if (read(to_child[0], &go, 1) != 1) _exit(4);
    errno = 0; r2 = fcntl(cf, F_SETLK, &cf_fl); e2 = (r2 == 0) ? 0 : errno;
    if (write(from_child[1], &e2, sizeof e2) != sizeof e2) _exit(3);
    _exit(0);
  }
  char go = 'x';
  if (write(to_child[1], &go, 1) != 1) perror("write go");
  int child_fcntl_err_before = -2;
  if (read(from_child[0], &child_fcntl_err_before, sizeof child_fcntl_err_before) != sizeof child_fcntl_err_before) child_fcntl_err_before = -2;
  close(lfd_b); // unrelated fd to the same file, in the lock-holding process
  if (write(to_child[1], &go, 1) != 1) perror("write go");
  int child_fcntl_err_after = -2;
  if (read(from_child[0], &child_fcntl_err_after, sizeof child_fcntl_err_after) != sizeof child_fcntl_err_after) child_fcntl_err_after = -2;
  waitpid(pid2, NULL, 0);
  close(lfd_a);
  close(to_child[0]); close(to_child[1]); close(from_child[0]); close(from_child[1]);
  unlink(p);

  printf("{\"case\":\"locks\",\"flock_same_proc_second_fd\":\"%s\","
         "\"fcntl_same_proc_second_fd\":\"%s\","
         "\"flock_child_process\":\"%s\",\"fcntl_child_process\":\"%s\","
         "\"fcntl_child_after_parent_closed_unrelated_fd\":\"%s\"}\n",
         errname(flock_same_proc_errno), errname(fcntl_same_proc_errno),
         errname(child_flock_err), errname(child_fcntl_err_before),
         errname(child_fcntl_err_after));
  fprintf(stderr, "  locks: flock same-proc=%s | fcntl same-proc=%s | child flock=%s | child fcntl=%s | after close unrelated fd=%s\n",
          errname(flock_same_proc_errno), errname(fcntl_same_proc_errno),
          errname(child_flock_err), errname(child_fcntl_err_before), errname(child_fcntl_err_after));
  (void)c; (void)d;
}

int main(int argc, char **argv) {
  if (argc < 2) { fprintf(stderr, "usage: %s <dir>\n", argv[0]); return 1; }
  snprintf(g_dir, sizeof g_dir, "%s", argv[1]);
  struct statvfs v;
  statvfs(g_dir, &v);

  printf("{\"meta\":{\"probe\":\"R10-probe\",\"niter\":%d,\"dir\":\"%s\","
         "\"F_FULLFSYNC\":%d,\"F_BARRIERFSYNC\":%d,\"f_bsize\":%lu,\"f_frsize\":%lu,"
         "\"fs_free_bytes\":%llu,\"fs_total_bytes\":%llu,\"f_namemax\":%lu}}\n",
         NITER, g_dir, F_FULLFSYNC, F_BARRIERFSYNC, (unsigned long)v.f_bsize,
         (unsigned long)v.f_frsize, (unsigned long long)v.f_bfree * v.f_frsize,
         (unsigned long long)v.f_blocks * v.f_frsize, (unsigned long)v.f_namemax);
  fprintf(stderr, "R10 probe: niter=%d dir=%s\n", NITER, g_dir);

  int sizes[3] = {4096, 65536, 1048576};
  const char *names[3] = {"fsync", "F_FULLFSYNC", "F_BARRIERFSYNC"};
  for (int s = 0; s < 3; s++) {
    for (int w = 0; w < 3; w++) {
      char tag[32];
      snprintf(tag, sizeof tag, "s%d_w%d", s, w);
      run_sync_case(names[w], sizes[s], w, NULL, tag);
    }
  }
  for (int s = 0; s < 3; s++) {
    run_write_case("write_only", sizes[s], -1, NULL);
    for (int w = 0; w < 3; w++) {
      char lab[64];
      snprintf(lab, sizeof lab, "write_plus_%s", names[w]);
      run_write_case(lab, sizes[s], w, NULL);
    }
  }
  run_dir_case(0, "dir_fsync");
  run_dir_case(1, "dir_F_FULLFSYNC");
  run_dir_case(2, "dir_F_BARRIERFSYNC");
  commit_sequence_test(4096, "commit_seq_barrier_file_fullfsync_dir", 2, 1);
  commit_sequence_test(65536, "commit_seq_barrier_file_fullfsync_dir", 2, 1);
  commit_sequence_test(1048576, "commit_seq_barrier_file_fullfsync_dir", 2, 1);
  commit_sequence_test(4096, "commit_seq_fsync_file_fsync_dir", 0, 0);
  commit_sequence_test(65536, "commit_seq_fsync_file_fsync_dir", 0, 0);
  commit_sequence_test(4096, "commit_seq_fullfsync_file_fullfsync_dir", 1, 1);
  commit_sequence_test(65536, "commit_seq_fullfsync_file_fullfsync_dir", 1, 1);
  clone_latency_test();
  clonefile_test();
  rename_atomicity_test();
  lock_tests();
  fprintf(stderr, "done\n");
  return 0;
}
