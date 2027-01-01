#define FUSE_USE_VERSION 26

#include <errno.h>
#include <fcntl.h>
#include <fuse/fuse.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <time.h>

#include "fuset_adapter.h"

static int x_getattr(const char *path, struct stat *st) {
    codex_attr attr;
    memset(&attr, 0, sizeof attr);
    int rc = codex_fs_getattr(path, &attr);
    if (rc < 0) {
        return rc;
    }
    memset(st, 0, sizeof *st);
    st->st_mode = (mode_t)attr.mode;
    st->st_nlink = (nlink_t)attr.nlink;
    st->st_size = (off_t)attr.size;
    st->st_mtime = (time_t)attr.mtime;
    st->st_blocks = (blkcnt_t)((attr.size + 511) / 512);
    struct fuse_context *ctx = fuse_get_context();
    st->st_uid = ctx ? ctx->uid : (uid_t)attr.uid;
    st->st_gid = ctx ? ctx->gid : (gid_t)attr.gid;
    return 0;
}

struct fill_ctx {
    void *buf;
    fuse_fill_dir_t filler;
};

static void emit_entry(void *ctx, const char *name, uint32_t mode) {
    struct fill_ctx *fill = (struct fill_ctx *)ctx;
    struct stat st;
    memset(&st, 0, sizeof st);
    st.st_mode = (mode_t)mode;
    fill->filler(fill->buf, name, &st, 0);
}

static int x_readdir(const char *path, void *buf, fuse_fill_dir_t filler, off_t offset,
                     struct fuse_file_info *fi) {
    (void)offset;
    (void)fi;
    struct fill_ctx fill;
    fill.buf = buf;
    fill.filler = filler;
    filler(buf, ".", NULL, 0);
    filler(buf, "..", NULL, 0);
    return codex_fs_readdir(path, emit_entry, &fill);
}

static int x_open(const char *path, struct fuse_file_info *fi) {
    return codex_fs_open(path, fi->flags);
}

static int x_read(const char *path, char *buf, size_t size, off_t offset,
                  struct fuse_file_info *fi) {
    (void)fi;
    if (offset < 0) {
        return -EINVAL;
    }
    if (size > 0x7fffffff) {
        size = 0x7fffffff;
    }
    return codex_fs_read(path, (uint64_t)offset, buf, (uint32_t)size);
}

static int x_write(const char *path, const char *buf, size_t size, off_t offset,
                   struct fuse_file_info *fi) {
    (void)fi;
    if (offset < 0) {
        return -EINVAL;
    }
    if (size > 0x7fffffff) {
        size = 0x7fffffff;
    }
    return codex_fs_write(path, (uint64_t)offset, buf, (uint32_t)size);
}

static int x_flush(const char *path, struct fuse_file_info *fi) {
    (void)fi;
    return codex_fs_flush(path);
}

static int x_release(const char *path, struct fuse_file_info *fi) {
    (void)fi;
    return codex_fs_flush(path);
}

static int x_fsync(const char *path, int datasync, struct fuse_file_info *fi) {
    (void)datasync;
    (void)fi;
    return codex_fs_flush(path);
}

static int x_create(const char *path, mode_t mode, struct fuse_file_info *fi) {
    (void)fi;
    return codex_fs_create(path, (uint32_t)mode);
}

static int x_unlink(const char *path) { return codex_fs_unlink(path); }

static int x_mkdir(const char *path, mode_t mode) {
    return codex_fs_mkdir(path, (uint32_t)mode);
}

static int x_rmdir(const char *path) { return codex_fs_rmdir(path); }

static int x_rename(const char *from, const char *to) { return codex_fs_rename(from, to); }

static int x_truncate(const char *path, off_t size) {
    if (size < 0) {
        return -EINVAL;
    }
    return codex_fs_truncate(path, (uint64_t)size);
}

static int x_statfs(const char *path, struct statvfs *st) {
    (void)path;
    uint64_t files = 0, used = 0, block_size = 0, total = 0;
    int rc = codex_fs_statfs(&files, &used, &block_size, &total);
    if (rc < 0) {
        return rc;
    }
    memset(st, 0, sizeof *st);
    unsigned long unit = block_size > 0 ? (unsigned long)block_size : 4096;
    st->f_bsize = unit;
    st->f_frsize = unit;
    st->f_blocks = (fsblkcnt_t)(total / unit);
    st->f_bfree = (fsblkcnt_t)((total > used ? total - used : 0) / unit);
    st->f_bavail = st->f_bfree;
    st->f_files = (fsfilcnt_t)files;
    st->f_ffree = 1000000;
    st->f_namemax = 255;
    return 0;
}

static int x_access(const char *path, int mask) { return codex_fs_access(path, mask); }

static int x_getxattr(const char *path, const char *name, char *buf, size_t size,
                      uint32_t position) {
    (void)position;
    return codex_fs_getxattr(path, name, buf, (uint32_t)size);
}

int codex_fuset_run(const char *argv0, const char *mountpoint, const char *opts) {
    struct fuse_operations ops;
    memset(&ops, 0, sizeof ops);
    ops.getattr = x_getattr;
    ops.readdir = x_readdir;
    ops.open = x_open;
    ops.read = x_read;
    ops.write = x_write;
    ops.flush = x_flush;
    ops.release = x_release;
    ops.fsync = x_fsync;
    ops.create = x_create;
    ops.unlink = x_unlink;
    ops.mkdir = x_mkdir;
    ops.rmdir = x_rmdir;
    ops.rename = x_rename;
    ops.truncate = x_truncate;
    ops.statfs = x_statfs;
    ops.access = x_access;
    ops.getxattr = x_getxattr;
    char *argv[6];
    argv[0] = (char *)argv0;
    argv[1] = (char *)"-f";
    argv[2] = (char *)"-o";
    argv[3] = (char *)opts;
    argv[4] = (char *)mountpoint;
    argv[5] = NULL;
    return fuse_main_real(5, argv, &ops, sizeof ops, NULL);
}
