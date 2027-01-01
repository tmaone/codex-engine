/* codex-mount-fuse — the thin libfuse-t adapter (2-R100 §13; ORD-190 T194).
 *
 * Every libfuse type stays on this side of the boundary. The Rust half receives plain C values
 * (`codex_attr`, `codex_dir_cb`, byte buffers) and answers from the transport-neutral `Volume`
 * (codex-vfs). The shim is the only place that knows which ABI is mounted: libfuse 2.9 as
 * FUSE-T ships it (`FUSE_USE_VERSION 26`).
 */
#ifndef CODEX_FUSET_ADAPTER_H
#define CODEX_FUSET_ADAPTER_H

#include <stdint.h>

typedef struct {
    uint64_t size;
    uint32_t mode;
    uint32_t uid;
    uint32_t gid;
    uint32_t nlink;
    uint64_t mtime;
    uint64_t blocks;
} codex_attr;

typedef void (*codex_dir_cb)(void *ctx, const char *name, uint32_t mode);

extern int codex_fs_getattr(const char *path, codex_attr *out);
extern int codex_fs_readdir(const char *path, codex_dir_cb cb, void *ctx);
extern int codex_fs_open(const char *path, int flags);
extern int codex_fs_read(const char *path, uint64_t offset, char *buf, uint32_t size);
extern int codex_fs_write(const char *path, uint64_t offset, const char *buf, uint32_t size);
extern int codex_fs_flush(const char *path);
extern int codex_fs_create(const char *path, uint32_t mode);
extern int codex_fs_unlink(const char *path);
extern int codex_fs_mkdir(const char *path, uint32_t mode);
extern int codex_fs_rmdir(const char *path);
extern int codex_fs_rename(const char *from, const char *to);
extern int codex_fs_truncate(const char *path, uint64_t size);
extern int codex_fs_statfs(uint64_t *files, uint64_t *used, uint64_t *block_size, uint64_t *total);
extern int codex_fs_access(const char *path, int mask);
extern int codex_fs_getxattr(const char *path, const char *name, char *buf, uint32_t size);

/* Run the libfuse-t main loop in the foreground against the mounted volume. `opts` is the
 * libfuse option string (`fsname=…,volname=…,subtype=…,default_permissions,backend=nfs[,ro]`). */
extern int codex_fuset_run(const char *argv0, const char *mountpoint, const char *opts);

#endif
