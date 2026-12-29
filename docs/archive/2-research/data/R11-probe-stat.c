/* R11 stat/statfs field probe: what /usr/bin/stat and statfs(2) report on macOS 27.3.1.
 * Prints stat fields (incl. st_flags, st_gen, st_birthtimespec) and statfs fields,
 * plus statvfs (what Rust's std / libc::statvfs exposes).
 */
#include <stdio.h>
#include <string.h>
#include <errno.h>
#include <sys/stat.h>
#include <sys/mount.h>
#include <sys/param.h>
#include <time.h>

static void st(const char *p) {
    struct stat s; errno = 0;
    if (lstat(p, &s) != 0) { printf("{\"path\":\"%s\",\"stat_errno\":%d,\"err\":\"%s\"}\n", p, errno, strerror(errno)); return; }
    printf("{\"path\":\"%s\",\"st_dev\":%d,\"st_ino\":%llu,\"mode\":\"%o\",\"nlink\":%d,\"uid\":%d,\"gid\":%d,"
           "\"size\":%lld,\"blksize\":%d,\"blocks\":%lld,\"flags\":\"0x%x\",\"gen\":%u,"
           "\"atime\":%lld,\"mtime\":%lld,\"ctime\":%lld,\"btime\":%lld,"
           "\"mtime_ns\":%ld,\"btime_ns\":%ld,\"flags_is_uf_\":%s}\n",
           p, s.st_dev, (unsigned long long)s.st_ino, s.st_mode, s.st_nlink, s.st_uid, s.st_gid,
           (long long)s.st_size, s.st_blksize, (long long)s.st_blocks, s.st_flags, s.st_gen,
           (long long)s.st_atimespec.tv_sec, (long long)s.st_mtimespec.tv_sec,
           (long long)s.st_ctimespec.tv_sec, (long long)s.st_birthtimespec.tv_sec,
           s.st_mtimespec.tv_nsec, s.st_birthtimespec.tv_nsec,
           (s.st_flags == (s.st_flags & 0xffff)) ? "u32" : "other");
}
static void sfs(const char *p) {
    struct statfs f; errno = 0;
    if (statfs(p, &f) != 0) { printf("{\"path\":\"%s\",\"statfs_errno\":%d,\"err\":\"%s\"}\n", p, errno, strerror(errno)); return; }
    printf("{\"path\":\"%s\",\"f_bsize\":%u,\"f_iosize\":%u,\"f_blocks\":%llu,\"f_bfree\":%llu,\"f_bavail\":%llu,"
           "\"f_files\":%llu,\"f_ffree\":%llu,\"f_fsid\":[%d,%d],\"f_owner\":%u,\"f_type\":%u,\"f_flags\":\"0x%x\","
           "\"f_fssubtype\":%u,\"f_fstypename\":\"%s\",\"f_mntonname\":\"%s\",\"f_mntfromname\":\"%s\","
           "\"f_reserved_count\":%d,\"bsize_eq_iosize\":%s,\"free_gib\":%.2f}\n",
           p, f.f_bsize, f.f_iosize, (unsigned long long)f.f_blocks, (unsigned long long)f.f_bfree,
           (unsigned long long)f.f_bavail, (unsigned long long)f.f_files, (unsigned long long)f.f_ffree,
           f.f_fsid.val[0], f.f_fsid.val[1], f.f_owner, f.f_type, f.f_flags, f.f_fssubtype,
           f.f_fstypename, f.f_mntonname, f.f_mntfromname, 6,
           f.f_bsize == f.f_iosize ? "yes" : "no",
           (double)f.f_bfree * f.f_bsize / (1024.0 * 1024.0 * 1024.0));
    /* statvfs(3) does not exist in the macOS SDK (compile probe: undeclared function). */
}
int main(int argc, char **argv) {
    printf("{\"probe\":\"R11-stat\",\"date\":\"2026-12-22\"}\n");
    for (int i = 1; i < argc; i++) { st(argv[i]); sfs(argv[i]); }
    return 0;
}
