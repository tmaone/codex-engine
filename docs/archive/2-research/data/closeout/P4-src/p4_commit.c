/* P4 commit-sequence step probe for the dm-flakey crash harness.
 * Emits JSON lines with rc/errno per §24.5 step.
 * Build: cc -O2 -o p4_commit p4_commit.c
 * Usage:
 *   p4_commit full    <dir> <target> <payload>
 *   p4_commit prepare <dir> <payload>          (create <dir>/.p4.tmp, write, fsync, close)
 *   p4_commit finish  <dir> <target>           (rename .p4.tmp -> target, fsync dir)
 *   p4_commit read    <path>
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

static const char *en(int e) {
  switch (e) {
  case 0: return "OK";
  case EIO: return "EIO";
  case ENOENT: return "ENOENT";
  case EEXIST: return "EEXIST";
  case ENOSPC: return "ENOSPC";
  case EROFS: return "EROFS";
  case EDQUOT: return "EDQUOT";
  case EACCES: return "EACCES";
  default: return "OTHER";
  }
}

struct res { int rc; int e; };

static struct res mk(const char *path, const char *payload) {
  struct res r = {-2, 0};
  errno = 0;
  int fd = open(path, O_CREAT | O_EXCL | O_WRONLY | O_NOFOLLOW, 0644);
  if (fd < 0) {
    printf("{\"probe\":\"commit\",\"step\":\"write_fsync_close_temp\",\"path\":\"%s\",\"open_rc\":-1,"
           "\"open_errno\":%d,\"open_err\":\"%s\"}\n", path, errno, en(errno));
    r.rc = -1; r.e = errno; return r;
  }
  printf("{\"probe\":\"commit\",\"step\":\"open_temp\",\"path\":\"%s\",\"open_rc\":%d}\n", path, fd >= 0 ? 0 : -1);
  r.rc = 0;
  if (write(fd, payload, strlen(payload)) != (ssize_t)strlen(payload)) { r.rc = -1; r.e = errno; }
  errno = 0;
  int f = fsync(fd);
  int fe = errno;
  int c = close(fd);
  printf("{\"probe\":\"commit\",\"step\":\"write_fsync_close_temp\",\"path\":\"%s\",\"write_rc\":%d,"
         "\"fsync_rc\":%d,\"fsync_errno\":%d,\"fsync_err\":\"%s\",\"close_rc\":%d}\n",
         path, r.rc, f, fe, en(fe), c);
  return (struct res){f, fe};
}

static struct res rename_and_dirsync(const char *dir, const char *from, const char *to) {
  errno = 0;
  int rc = rename(from, to);
  int e = errno;
  printf("{\"probe\":\"commit\",\"step\":\"rename\",\"from\":\"%s\",\"to\":\"%s\",\"rc\":%d,\"errno\":%d,"
         "\"err\":\"%s\"}\n", from, to, rc, e, en(e));
  int dfd = open(dir, O_RDONLY | O_DIRECTORY);
  errno = 0;
  int ds = dfd < 0 ? -1 : fsync(dfd);
  int de = errno;
  if (dfd >= 0) close(dfd);
  printf("{\"probe\":\"commit\",\"step\":\"dir_fsync\",\"dir\":\"%s\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\"}\n",
         dir, ds, de, en(de));
  return (struct res){ds, de};
}

static void readback(const char *path) {
  int fd = open(path, O_RDONLY);
  if (fd < 0) {
    printf("{\"probe\":\"commit\",\"step\":\"readback\",\"path\":\"%s\",\"exists\":0,\"errno\":%d,\"err\":\"%s\"}\n",
           path, errno, en(errno));
    return;
  }
  char b[128];
  ssize_t n = read(fd, b, sizeof b - 1);
  if (n < 0) n = 0;
  b[n] = 0;
  struct stat st;
  fstat(fd, &st);
  printf("{\"probe\":\"commit\",\"step\":\"readback\",\"path\":\"%s\",\"exists\":1,\"size\":%lld,\"content\":\"%s\"}\n",
         path, (long long)st.st_size, b);
  close(fd);
}

int main(int argc, char **argv) {
  if (argc < 3) { fprintf(stderr, "usage\n"); return 2; }
  const char *mode = argv[1];
  if (!strcmp(mode, "full") && argc >= 5) {
    const char *dir = argv[2], *tgt = argv[3], *payload = argv[4];
    char tmp[512];
    snprintf(tmp, sizeof tmp, "%s/.p4.tmp", dir);
    mk(tmp, payload);
    rename_and_dirsync(dir, tmp, tgt);
    readback(tgt);
    return 0;
  }
  if (!strcmp(mode, "prepare") && argc >= 4) {
    const char *dir = argv[2], *payload = argv[3];
    char tmp[512];
    snprintf(tmp, sizeof tmp, "%s/.p4.tmp", dir);
    mk(tmp, payload);
    return 0;
  }
  if (!strcmp(mode, "finish") && argc >= 4) {
    const char *dir = argv[2], *tgt = argv[3];
    char tmp[512];
    snprintf(tmp, sizeof tmp, "%s/.p4.tmp", dir);
    rename_and_dirsync(dir, tmp, tgt);
    return 0;
  }
  if (!strcmp(mode, "read") && argc >= 3) {
    readback(argv[2]);
    return 0;
  }
  fprintf(stderr, "bad args\n");
  return 2;
}
