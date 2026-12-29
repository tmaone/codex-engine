/* R11 peer-credential probe: macOS 27.3.1 (26C91) arm64.
 * Probes getsockopt(SOL_LOCAL, ...) for every LOCAL_PEER* option the macOS 27
 * headers define, plus getpeereid(3), on (i) a SOCK_STREAM socketpair, (ii) an
 * accepted AF_UNIX stream connection, (iii) a SOCK_DGRAM socketpair, and
 * (iv) the accepted socket after the peer fd has been closed (identity retention).
 * Read-only; writes only its own socket in $R11_SCRATCH.
 * Build: clang -O2 -o r11_peer r11_peer.c
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
#include <stdint.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/stat.h>

static const char *ename(int e) { return strerror(e); }

static void probe_opt(int fd, const char *kind, int opt, const char *name,
                      const char *label) {
    unsigned char buf[128];
    memset(buf, 0xAA, sizeof buf);
    socklen_t len = sizeof buf;
    errno = 0;
    int rc = getsockopt(fd, SOL_LOCAL, opt, buf, &len);
    int e = errno;
    printf("{\"socket\":\"%s\",\"peer\":\"%s\",\"opt\":\"%s\",\"optnum\":0x%03x,"
           "\"rc\":%d,\"errno\":%d,\"errno_name\":\"%s\",\"out_len\":%u,\"hex\":\"",
           kind, label, name, opt, rc, e, rc ? ename(e) : "ok", (unsigned)len);
    for (unsigned i = 0; i < (len > 128 ? 128 : len); i++) printf("%02x", buf[i]);
    printf("\"");
    if (rc == 0) {
        if (opt == LOCAL_PEERCRED && len >= 8) {
            /* struct xucred { u_int cr_version; uid_t cr_uid; short cr_ngroups; gid_t cr_groups[16]; } */
            uint32_t ver, uid; int16_t ng;
            memcpy(&ver, buf, 4); memcpy(&uid, buf + 4, 4); memcpy(&ng, buf + 8, 2);
            printf(",\"cr_version\":%u,\"cr_uid\":%u,\"cr_ngroups\":%d,\"cr_groups\":[", ver, uid, ng);
            for (int i = 0; i < ng && i < 16 && 12 + 4 * (i + 1) <= (int)len; i++) {
                uint32_t g; memcpy(&g, buf + 12 + 4 * i, 4);
                printf("%s%u", i ? "," : "", g);
            }
            printf("]");
        } else if ((opt == LOCAL_PEERPID || opt == LOCAL_PEEREPID) && len >= 4) {
            int32_t pid; memcpy(&pid, buf, 4);
            printf(",\"pid\":%d", pid);
        } else if (opt == LOCAL_PEERTOKEN && len >= 32) {
            uint32_t t[8]; memcpy(t, buf, 32);
            /* audit_token_t: auid,euid,egid,ruid,rgid,pid,asid,pidversion */
            printf(",\"auid\":%u,\"euid\":%u,\"egid\":%u,\"ruid\":%u,\"rgid\":%u,"
                   "\"token_pid\":%u,\"asid\":%u,\"pidversion\":%u",
                   t[0], t[1], t[2], t[3], t[4], t[5], t[6], t[7]);
        } else if ((opt == LOCAL_PEERUUID || opt == LOCAL_PEEREUUID) && len >= 16) {
            printf(",\"uuid\":\"");
            for (int i = 0; i < 16; i++) printf("%s%02x", (i == 4 || i == 6 || i == 8 || i == 10) ? "-" : "", buf[i]);
            printf("\"");
        }
    }
    printf("},\n");
}

static void run_case(int fd, const char *kind, const char *label) {
    probe_opt(fd, kind, LOCAL_PEERCRED, "LOCAL_PEERCRED", label);
    probe_opt(fd, kind, LOCAL_PEERPID,   "LOCAL_PEERPID",   label);
#ifdef LOCAL_PEEREPID
    probe_opt(fd, kind, LOCAL_PEEREPID,  "LOCAL_PEEREPID",  label);
#endif
    probe_opt(fd, kind, LOCAL_PEERUUID,  "LOCAL_PEERUUID",  label);
#ifdef LOCAL_PEEREUUID
    probe_opt(fd, kind, LOCAL_PEEREUUID, "LOCAL_PEEREUUID", label);
#endif
    probe_opt(fd, kind, LOCAL_PEERTOKEN, "LOCAL_PEERTOKEN", label);
    uid_t u = (uid_t)-1; gid_t g = (gid_t)-1; errno = 0;
    int rc = getpeereid(fd, &u, &g); int e = errno;
    printf("{\"socket\":\"%s\",\"peer\":\"%s\",\"opt\":\"getpeereid\",\"rc\":%d,"
           "\"errno\":%d,\"errno_name\":\"%s\",\"uid\":%d,\"gid\":%d},\n",
           kind, label, rc, e, rc ? ename(e) : "ok", (int)u, (int)g);
    socklen_t z = 0; errno = 0;
    int rcz = getsockopt(fd, SOL_LOCAL, LOCAL_PEERTOKEN, NULL, &z); int ez = errno;
    printf("{\"socket\":\"%s\",\"peer\":\"%s\",\"opt\":\"LOCAL_PEERTOKEN_nullbuf\","
           "\"rc\":%d,\"errno\":%d,\"errno_name\":\"%s\",\"out_len\":%u},\n",
           kind, label, rcz, ez, rcz ? ename(ez) : "ok", (unsigned)z);
    printf("{\"socket\":\"%s\",\"peer\":\"%s\",\"opt\":\"consts\",\"SOL_LOCAL\":%d,"
           "\"LOCAL_PEERCRED\":%d,\"LOCAL_PEERPID\":%d,\"LOCAL_PEERUUID\":%d,"
           "\"LOCAL_PEERTOKEN\":%d,\"getpid\":%d,\"geteuid\":%d,\"getegid\":%d},\n",
           kind, label, SOL_LOCAL, LOCAL_PEERCRED, LOCAL_PEERPID,
           LOCAL_PEERUUID, LOCAL_PEERTOKEN, getpid(), (int)geteuid(), (int)getegid());
}

int main(void) {
    printf("{\"probe\":\"R11-peer\",\"date\":\"2026-12-22\",\"host\":\"macOS 27.3.1 26C91 arm64\"}\n");
    int sv[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv) == 0) {
        run_case(sv[0], "socketpair_stream", "peer0_from_1");
        run_case(sv[1], "socketpair_stream", "peer1_from_0");
        close(sv[0]); close(sv[1]);
    } else printf("{\"error\":\"socketpair_stream\",\"errno\":\"%s\"},\n", ename(errno));

    const char *dir = getenv("R11_SCRATCH");
    if (!dir) dir = ".";
    char path[512];
    snprintf(path, sizeof path, "%s/peer.sock", dir);
    unlink(path);
    int ls = socket(AF_UNIX, SOCK_STREAM, 0);
    struct sockaddr_un su; memset(&su, 0, sizeof su);
    su.sun_family = AF_UNIX; snprintf(su.sun_path, sizeof su.sun_path, "%s", path);
    if (bind(ls, (struct sockaddr *)&su, sizeof su) != 0) {
        printf("{\"error\":\"bind\",\"errno\":\"%s\"},\n", ename(errno));
    } else if (listen(ls, 4) != 0) {
        printf("{\"error\":\"listen\",\"errno\":\"%s\"},\n", ename(errno));
    } else {
        int cs = socket(AF_UNIX, SOCK_STREAM, 0);
        if (connect(cs, (struct sockaddr *)&su, sizeof su) != 0) {
            printf("{\"error\":\"connect\",\"errno\":\"%s\"},\n", ename(errno));
        } else {
            int as = accept(ls, NULL, NULL);
            if (as < 0) { printf("{\"error\":\"accept\",\"errno\":\"%s\"},\n", ename(errno)); }
            else {
                run_case(as, "unix_listen", "server_side");
                close(cs);
                probe_opt(as, "unix_listen", LOCAL_PEERTOKEN, "LOCAL_PEERTOKEN_after_peer_close", "server_side");
                probe_opt(as, "unix_listen", LOCAL_PEERPID,   "LOCAL_PEERPID_after_peer_close",   "server_side");
                probe_opt(as, "unix_listen", LOCAL_PEERCRED,  "LOCAL_PEERCRED_after_peer_close",  "server_side");
                close(as);
            }
        }
        close(ls);
    }
    unlink(path);

    if (socketpair(AF_UNIX, SOCK_DGRAM, 0, sv) == 0) {
        run_case(sv[0], "socketpair_dgram", "peer0_from_1");
        close(sv[0]); close(sv[1]);
    }
    return 0;
}
