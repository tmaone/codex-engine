/* P4 statvfs vs statfs vs statx(STATX_WRITE_ATOMIC) probe (Linux).
 * Emits JSON lines. Build: cc -O2 -o p4_statvfs p4_statvfs.c
 * Usage: p4_statvfs <path> [<path>...]
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/syscall.h>
#include <sys/vfs.h>
#include <unistd.h>

#ifndef STATX_WRITE_ATOMIC
#define STATX_WRITE_ATOMIC 0x00010000U
#endif
#ifndef STATX_DIOALIGN
#define STATX_DIOALIGN 0x00002000U
#endif
#ifndef STATX_SUBVOL
#define STATX_SUBVOL 0x00008000U
#endif

struct p4_ts {
  int64_t tv_sec;
  uint32_t tv_nsec;
  int32_t pad;
};
struct p4_statx {
  uint32_t stx_mask;
  uint32_t stx_blksize;
  uint64_t stx_attributes;
  uint32_t stx_nlink, stx_uid, stx_gid;
  uint16_t stx_mode, spare0;
  uint64_t stx_ino, stx_size, stx_blocks, stx_attributes_mask;
  struct p4_ts atime, btime, ctime, mtime;
  uint32_t rdev_major, rdev_minor, dev_major, dev_minor;
  uint64_t stx_mnt_id;
  uint32_t stx_dio_mem_align, stx_dio_offset_align;
  uint64_t stx_subvol;
  uint32_t stx_atomic_write_unit_min, stx_atomic_write_unit_max, stx_atomic_write_segments_max;
  uint32_t spare1;
  uint64_t spare3[9];
};

static const char *en(int e) {
  switch (e) {
  case 0: return "OK";
  case EINVAL: return "EINVAL";
  case ENOSYS: return "ENOSYS";
  case EOPNOTSUPP: return "EOPNOTSUPP";
  case EPERM: return "EPERM";
  case ENOENT: return "ENOENT";
  default: return "OTHER";
  }
}

int main(int argc, char **argv) {
  for (int ai = 1; ai < argc; ai++) {
    const char *p = argv[ai];
    struct statvfs sv;
    memset(&sv, 0, sizeof sv);
    errno = 0;
    int rc = statvfs(p, &sv);
    int e = errno;
    printf("{\"probe\":\"statvfs\",\"path\":\"%s\",\"call\":\"statvfs\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\","
           "\"f_bsize\":%lu,\"f_frsize\":%lu,\"f_blocks\":%llu,\"f_bfree\":%llu,\"f_bavail\":%llu,"
           "\"f_files\":%llu,\"f_ffree\":%llu,\"f_favail\":%llu,\"f_flag\":%lu,\"f_namemax\":%lu}\n",
           p, rc, e, en(e), (unsigned long)sv.f_bsize, (unsigned long)sv.f_frsize,
           (unsigned long long)sv.f_blocks, (unsigned long long)sv.f_bfree,
           (unsigned long long)sv.f_bavail, (unsigned long long)sv.f_files,
           (unsigned long long)sv.f_ffree, (unsigned long long)sv.f_favail,
           (unsigned long)sv.f_flag, (unsigned long)sv.f_namemax);

    struct statfs sf;
    memset(&sf, 0, sizeof sf);
    errno = 0;
    rc = statfs(p, &sf);
    e = errno;
    printf("{\"probe\":\"statvfs\",\"path\":\"%s\",\"call\":\"statfs\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\","
           "\"f_type\":%lu,\"f_typehex\":\"0x%lx\",\"f_bsize\":%lu,\"f_blocks\":%llu,\"f_bfree\":%llu,"
           "\"f_bavail\":%llu,\"f_files\":%llu,\"f_ffree\":%llu,\"f_fsid\":[%d,%d],\"f_namelen\":%lu,"
           "\"f_frsize\":%lu,\"f_flags\":%lu,\"f_flagshex\":\"0x%lx\"}\n",
           p, rc, e, en(e), (unsigned long)sf.f_type, (unsigned long)sf.f_type,
           (unsigned long)sf.f_bsize, (unsigned long long)sf.f_blocks,
           (unsigned long long)sf.f_bfree, (unsigned long long)sf.f_bavail,
           (unsigned long long)sf.f_files, (unsigned long long)sf.f_ffree, sf.f_fsid.__val[0],
           sf.f_fsid.__val[1], (unsigned long)sf.f_namelen, (unsigned long)sf.f_frsize,
           (unsigned long)sf.f_flags, (unsigned long)sf.f_flags);

    struct p4_statx sx;
    memset(&sx, 0, sizeof sx);
    errno = 0;
    long sr = syscall(SYS_statx, AT_FDCWD, p, AT_STATX_SYNC_AS_STAT,
                      0x00017fffU /* BASIC|TYPE|MODE|NLINK|UID|GID|ATIME|MTIME|CTIME|INO|SIZE|
                                     BLOCKS|BTIME|MNT_ID|DIOALIGN|SUBVOL|WRITE_ATOMIC */,
                      &sx);
    e = errno;
    printf("{\"probe\":\"statvfs\",\"path\":\"%s\",\"call\":\"statx\",\"rc\":%ld,\"errno\":%d,\"err\":\"%s\","
           "\"stx_blksize\":%u,\"stx_maskhex\":\"0x%x\",\"stx_attributes_maskhex\":\"0x%llx\","
           "\"write_atomic_supported\":%d,\"atomic_unit_min\":%u,\"atomic_unit_max\":%u,"
           "\"atomic_segments_max\":%u,\"dio_mem_align\":%u,\"dio_offset_align\":%u,\"stx_subvol\":%llu}\n",
           p, sr, e, en(e), sx.stx_blksize, sx.stx_mask, (unsigned long long)sx.stx_attributes_mask,
           (sx.stx_mask & STATX_WRITE_ATOMIC) ? 1 : 0, sx.stx_atomic_write_unit_min,
           sx.stx_atomic_write_unit_max, sx.stx_atomic_write_segments_max, sx.stx_dio_mem_align,
           sx.stx_dio_offset_align, (unsigned long long)sx.stx_subvol);
  }
  return 0;
}
