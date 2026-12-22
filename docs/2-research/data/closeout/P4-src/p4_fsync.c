/* P4 write-gate probe for Linux: fsync/fdatasync latency, FICLONE, RWF_ATOMIC,
 * temp->fsync->rename->dirfsync commit sequence, flock/fcntl semantics.
 * Emits JSON lines. Build: cc -O2 -o p4_fsync p4_fsync.c
 * Usage: p4_fsync <dir> <label>
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifndef RWF_ATOMIC
#define RWF_ATOMIC 0x00000040
#endif
#ifndef FICLONE
#define FICLONE _IOW(0x94, 9, int)
#endif
#ifndef FICLONERANGE
#define FICLONERANGE _IOW(0x94, 13, struct file_clone_range)
#endif

static long now_ns(void) {
  struct timespec ts;
  clock_gettime(CLOCK_MONOTONIC, &ts);
  return ts.tv_sec * 1000000000L + ts.tv_nsec;
}

static int cmpl(const void *a, const void *b) {
  long x = *(const long *)a, y = *(const long *)b;
  return (x > y) - (x < y);
}

static const char *en(int e) {
  switch (e) {
  case 0: return "OK";
  case EINVAL: return "EINVAL";
  case EOPNOTSUPP: return "EOPNOTSUPP";
  case ENOSYS: return "ENOSYS";
  case EXDEV: return "EXDEV";
  case EBADF: return "EBADF";
  case ETXTBSY: return "ETXTBSY";
  case EPERM: return "EPERM";
  case ENOTTY: return "ENOTTY";
  case EIO: return "EIO";
  case EACCES: return "EACCES";
  case EROFS: return "EROFS";
  case EAGAIN: return "EAGAIN";
  case ENOENT: return "ENOENT";
  default: return "OTHER";
  }
}

static void pct(const char *phase, const char *variant, long *a, int n, int errors) {
  qsort(a, n, sizeof(long), cmpl);
  long p50 = a[n / 2], p90 = a[(int)(0.90 * (n - 1))], p99 = a[(int)(0.99 * (n - 1))], mx = a[n - 1];
  double mean = 0;
  for (int i = 0; i < n; i++) mean += (double)a[i];
  mean /= n;
  printf("{\"probe\":\"fsync\",\"phase\":\"%s\",\"variant\":\"%s\",\"n\":%d,\"errors\":%d,"
         "\"p50_us\":%.1f,\"p90_us\":%.1f,\"p99_us\":%.1f,\"max_us\":%ld,\"mean_us\":%.1f}\n",
         phase, variant, n, errors, (double)p50 / 1000.0, (double)p90 / 1000.0, (double)p99 / 1000.0,
         mx / 1000, mean / 1000.0);
}

static char *mkbuf(size_t n, int seed) {
  char *b;
  if (posix_memalign((void **)&b, 4096, n) != 0) { perror("memalign"); exit(1); }
  for (size_t i = 0; i < n; i++) b[i] = (char)((i * 31 + seed) & 0xff);
  return b;
}

static void sync_matrix(const char *dir) {
  char path[512];
  int N = 100;
  long *t = calloc(N, sizeof(long));
  char *buf = mkbuf(4096, 1);

  for (int mode = 0; mode < 4; mode++) {
    const char *name = mode == 0 ? "fsync" : mode == 1 ? "fdatasync" : mode == 2 ? "odsync" : "write_only";
    snprintf(path, sizeof path, "%s/sync_%s.dat", dir, name);
    int fd = open(path, O_CREAT | O_TRUNC | O_RDWR | (mode == 2 ? O_DSYNC : 0), 0644);
    if (fd < 0) { perror("open sync"); continue; }
    int errors = 0;
    if (mode == 0 || mode == 3) { /* prime the file so offset 0 exists */ if (pwrite(fd, buf, 4096, 0) != 4096) errors++; }
    for (int i = 0; i < N; i++) {
      memset(buf, i & 0xff, 4096);
      long a = now_ns();
      if (pwrite(fd, buf, 4096, 0) != 4096) errors++;
      if (mode == 0) { if (fsync(fd) != 0) errors++; }
      else if (mode == 1) { if (fdatasync(fd) != 0) errors++; }
      long b = now_ns();
      t[i] = b - a;
    }
    close(fd);
    pct("sync_4k", name, t, N, errors);
  }
  free(buf);
  free(t);
}

static void ficlone_test(const char *dir) {
  char src[512], dst[512], dst2[512];
  snprintf(src, sizeof src, "%s/clone_src.bin", dir);
  snprintf(dst, sizeof dst, "%s/clone_dst.bin", dir);
  snprintf(dst2, sizeof dst2, "%s/clone_dst2.bin", dir);
  size_t sz = 4u << 20;
  char *buf = mkbuf(sz, 7);
  int fd = open(src, O_CREAT | O_TRUNC | O_WRONLY, 0644);
  if (fd < 0) { perror("open src"); return; }
  if (write(fd, buf, sz) != (ssize_t)sz) perror("write src");
  fsync(fd);
  close(fd);
  unlink(dst);
  unlink(dst2);

  int sfd = open(src, O_RDONLY);
  int dfd = open(dst, O_CREAT | O_EXCL | O_WRONLY, 0644);
  errno = 0;
  long rc = ioctl(dfd, FICLONE, sfd);
  int e = errno;
  struct stat ss, ds;
  fstat(sfd, &ss);
  fstat(dfd, &ds);
  printf("{\"probe\":\"fsync\",\"phase\":\"ficlone\",\"call\":\"FICLONE\",\"size\":%zu,\"rc\":%ld,\"errno\":%d,"
         "\"err\":\"%s\",\"src_blocks\":%lld,\"dst_blocks\":%lld,\"src_ino\":%llu,\"dst_ino\":%llu}\n",
         sz, rc, e, en(e), (long long)ss.st_blocks, (long long)ds.st_blocks,
         (unsigned long long)ss.st_ino, (unsigned long long)ds.st_ino);
  close(dfd);
  /* content equality check */
  int chk = 0;
  if (rc == 0) {
    char *a = mkbuf(sz, 0), *b = mkbuf(sz, 0);
    int f2 = open(dst, O_RDONLY);
    ssize_t r1 = pread(sfd, a, sz, 0), r2 = pread(f2, b, sz, 0);
    if (r1 == (ssize_t)sz && r2 == (ssize_t)sz) chk = memcmp(a, b, sz) == 0;
    printf("{\"probe\":\"fsync\",\"phase\":\"ficlone\",\"call\":\"verify_content\",\"equal\":%d,"
           "\"dst_blocks_after_read\":%lld}\n", chk, (long long)ds.st_blocks);
    close(f2);
    free(a); free(b);
  }
  /* FICLONERANGE variant */
  int dfd2 = open(dst2, O_CREAT | O_EXCL | O_WRONLY, 0644);
  struct file_clone_range { int64_t src_fd; uint64_t src_offset, src_length, dest_offset; } rng;
  rng.src_fd = sfd; rng.src_offset = 0; rng.src_length = sz; rng.dest_offset = 0;
  errno = 0;
  long rc2 = ioctl(dfd2, FICLONERANGE, &rng);
  int e2 = errno;
  printf("{\"probe\":\"fsync\",\"phase\":\"ficlone\",\"call\":\"FICLONERANGE\",\"rc\":%ld,\"errno\":%d,\"err\":\"%s\"}\n",
         rc2, e2, en(e2));
  close(dfd2);
  close(sfd);
  unlink(src); unlink(dst); unlink(dst2);
  free(buf);
}

static void rwf_atomic_test(const char *dir) {
  char path[512];
  snprintf(path, sizeof path, "%s/atomic.dat", dir);
  int fd = open(path, O_CREAT | O_TRUNC | O_RDWR, 0644);
  if (fd >= 0) { if (ftruncate(fd, 1 << 20) != 0) perror("ftruncate"); close(fd); }

  /* sizes to try: 4096, 512, 8192, 16384, 65536 */
  size_t sizes[] = {4096, 512, 8192, 16384, 65536};
  for (int direct = 1; direct >= 0; direct--) {
    int f = open(path, O_RDWR | (direct ? O_DIRECT : 0));
    if (f < 0) { perror("open atomic"); continue; }
    for (unsigned s = 0; s < sizeof sizes / sizeof sizes[0]; s++) {
      size_t len = sizes[s];
      char *buf = mkbuf(len, 3);
      struct iovec iov = {.iov_base = buf, .iov_len = len};
      errno = 0;
      long rc = syscall(SYS_pwritev2, f, &iov, 1, (long)0, (long)RWF_ATOMIC);
      int e = errno;
      printf("{\"probe\":\"fsync\",\"phase\":\"rwf_atomic\",\"direct\":%d,\"len\":%zu,\"flags\":\"RWF_ATOMIC\","
             "\"rc\":%ld,\"errno\":%d,\"err\":\"%s\"}\n", direct, len, rc, e, en(e));
      free(buf);
    }
    close(f);
  }
  /* RWF_DSYNC + RWF_ATOMIC combined, O_DIRECT, 4096 */
  int f = open(path, O_RDWR | O_DIRECT);
  if (f >= 0) {
    char *buf = mkbuf(4096, 4);
    struct iovec iov = {.iov_base = buf, .iov_len = 4096};
    errno = 0;
    long rc = syscall(SYS_pwritev2, f, &iov, 1, (long)0, (long)(RWF_ATOMIC | 0x2 /* RWF_DSYNC */));
    printf("{\"probe\":\"fsync\",\"phase\":\"rwf_atomic\",\"direct\":1,\"len\":4096,"
           "\"flags\":\"RWF_ATOMIC|RWF_DSYNC\",\"rc\":%ld,\"errno\":%d,\"err\":\"%s\"}\n", rc, errno, en(errno));
    free(buf);
    close(f);
  }
  unlink(path);
}

/* variant: 0 fsync+dirsync, 1 fdatasync+dirsync, 2 fsync no dirsync */
static void commit_seq(const char *dir, const char *variant, int vmode) {
  char tmp[512], tgt[512], act[512];
  snprintf(tgt, sizeof tgt, "%s/commit_target_%s.txt", dir, variant);
  int N = 100;
  long *tot = calloc(N, sizeof(long)), *tsync = calloc(N, sizeof(long)), *tren = calloc(N, sizeof(long));
  long *tdir = calloc(N, sizeof(long));
  char *buf = mkbuf(4096, 9);
  int errors = 0;
  int dfd = open(dir, O_RDONLY | O_DIRECTORY);
  for (int i = 0; i < N; i++) {
    snprintf(tmp, sizeof tmp, "%s/.commit_tmp_%s_%d", dir, variant, i);
    snprintf(act, sizeof act, "%s", tmp);
    long t0 = now_ns();
    int f = open(tmp, O_CREAT | O_EXCL | O_WRONLY | O_NOFOLLOW, 0644);
    if (f < 0) { errors++; printf("{\"probe\":\"fsync\",\"phase\":\"commit_err\",\"variant\":\"%s\",\"open\":\"%s\"}\n", variant, strerror(errno)); continue; }
    memset(buf, i & 0xff, 4096);
    if (write(f, buf, 4096) != 4096) errors++;
    long t1 = now_ns();
    if (vmode == 1) { if (fdatasync(f) != 0) errors++; }
    else { if (fsync(f) != 0) errors++; }
    long t2 = now_ns();
    close(f);
    if (rename(tmp, tgt) != 0) { errors++; perror("rename"); }
    long t3 = now_ns();
    if (vmode != 2) { if (fsync(dfd) != 0) errors++; }
    long t4 = now_ns();
    tot[i] = t4 - t0; tsync[i] = t2 - t1; tren[i] = t3 - t2; tdir[i] = t4 - t3;
    (void)act;
  }
  close(dfd);
  pct("commit", variant, tot, N, errors);
  pct("commit_temp_sync", variant, tsync, N, 0);
  pct("commit_rename", variant, tren, N, 0);
  pct("commit_dir_sync", variant, tdir, N, 0);
  printf("{\"probe\":\"fsync\",\"phase\":\"commit_env\",\"variant\":\"%s\",\"iters\":%d,\"errors\":%d}\n", variant, N, errors);
  free(buf); free(tot); free(tsync); free(tren); free(tdir);
}

static void lock_test(const char *dir) {
  char p[512];
  snprintf(p, sizeof p, "%s/lockfile", dir);
  int f1 = open(p, O_CREAT | O_RDWR, 0644);
  int f2 = open(p, O_RDWR);
  errno = 0;
  int rc = flock(f1, LOCK_EX | LOCK_NB);
  int e = errno;
  errno = 0;
  int rc2 = flock(f2, LOCK_EX | LOCK_NB);
  int e2 = errno;
  printf("{\"probe\":\"fsync\",\"phase\":\"locks\",\"test\":\"flock_same_process_second_fd\","
         "\"first_rc\":%d,\"first_errno\":%d,\"second_rc\":%d,\"second_errno\":%d,\"second_err\":\"%s\"}\n",
         rc, e, rc2, e2, en(e2));
  /* fcntl: per-process */
  struct flock fl = {.l_type = F_WRLCK, .l_whence = SEEK_SET, .l_start = 0, .l_len = 0};
  errno = 0;
  int c1 = fcntl(f1, F_SETLK, &fl);
  int ce1 = errno;
  errno = 0;
  int c2 = fcntl(f2, F_SETLK, &fl);
  int ce2 = errno;
  printf("{\"probe\":\"fsync\",\"phase\":\"locks\",\"test\":\"fcntl_same_process_second_fd\","
         "\"first_rc\":%d,\"first_errno\":%d,\"second_rc\":%d,\"second_errno\":%d,\"second_err\":\"%s\"}\n",
         c1, ce1, c2, ce2, en(ce2));
  printf("{\"probe\":\"fsync\",\"phase\":\"locks\",\"test\":\"flock_then_fcntl_same_fd\","
         "\"fcntl_rc\":%d,\"fcntl_errno\":%d,\"fcntl_err\":\"%s\"}\n", c1, ce1, en(ce1));
  /* fork: child tries flock while parent holds it */
  pid_t ch = fork();
  if (ch == 0) {
    int f3 = open(p, O_RDWR);
    errno = 0;
    int r = flock(f3, LOCK_EX | LOCK_NB);
    printf("{\"probe\":\"fsync\",\"phase\":\"locks\",\"test\":\"flock_child_vs_parent\",\"rc\":%d,"
           "\"errno\":%d,\"err\":\"%s\"}\n", r, errno, en(errno));
    fflush(stdout);
    _exit(0);
  }
  waitpid(ch, NULL, 0);
  close(f1); close(f2);
  unlink(p);
}

int main(int argc, char **argv) {
  const char *dir = argc > 1 ? argv[1] : "/tmp/p4-fsync";
  const char *label = argc > 2 ? argv[2] : "unlabeled";
  struct utsname un;
  uname(&un);
  printf("{\"probe\":\"fsync\",\"phase\":\"env\",\"label\":\"%s\",\"dir\":\"%s\",\"kernel\":\"%s\","
         "\"machine\":\"%s\",\"uid\":%u}\n", label, dir, un.release, un.machine, (unsigned)getuid());
  if (argc > 3 && !strcmp(argv[3], "locks")) {
    lock_test(dir);
    return 0;
  }
  sync_matrix(dir);
  ficlone_test(dir);
  rwf_atomic_test(dir);
  commit_seq(dir, "fsync_dirfsync", 0);
  commit_seq(dir, "fdatasync_dirfsync", 1);
  commit_seq(dir, "fsync_nodirsync", 2);
  lock_test(dir);
  return 0;
}
