/* P4 peer-credential probe for Linux (socketpair / accepted / dgram).
 * Emits one JSON object per line. Build: cc -O2 -o p4_peer p4_peer.c
 */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <sys/un.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <unistd.h>

#ifndef SO_PEERPIDFD
#define SO_PEERPIDFD 77
#endif
#ifndef SO_PEERGROUPS
#define SO_PEERGROUPS 59
#endif

static const char *errname(int e) {
  switch (e) {
  case 0: return "OK";
  case ENOTCONN: return "ENOTCONN";
  case ESRCH: return "ESRCH";
  case ENODATA: return "ENODATA";
  case EINVAL: return "EINVAL";
  case EOPNOTSUPP: return "EOPNOTSUPP";
  case ERANGE: return "ERANGE";
  case EBADF: return "EBADF";
  case EFAULT: return "EFAULT";
  default: return "OTHER";
  }
}

static void describe(int fd, const char *tag) {
  struct ucred u;
  socklen_t ul = sizeof u;
  memset(&u, 0, sizeof u);
  errno = 0;
  int rc = getsockopt(fd, SOL_SOCKET, SO_PEERCRED, &u, &ul);
  int e = errno;
  printf("{\"probe\":\"peer\",\"step\":\"%s\",\"opt\":\"SO_PEERCRED\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\","
         "\"len\":%u,\"pid\":%d,\"uid\":%u,\"gid\":%u}\n",
         tag, rc, e, errname(e), (unsigned)ul, u.pid, u.uid, u.gid);

  int pidfd = -1;
  socklen_t pl = sizeof pidfd;
  errno = 0;
  rc = getsockopt(fd, SOL_SOCKET, SO_PEERPIDFD, &pidfd, &pl);
  e = errno;
  int alive = -1, closed = -1, fdflags = -1;
  char linkbuf[64] = "";
  if (rc == 0 && pidfd >= 0) {
    long r = syscall(SYS_pidfd_send_signal, pidfd, 0, NULL, 0);
    alive = (r == 0) ? 1 : 0;
    char p[64];
    snprintf(p, sizeof p, "/proc/self/fdinfo/%d", pidfd);
    char lb[128];
    snprintf(lb, sizeof lb, "/proc/self/fd/%d", pidfd);
    ssize_t n = readlink(lb, linkbuf, sizeof linkbuf - 1);
    if (n < 0) strcpy(linkbuf, "?");
    else linkbuf[n] = 0;
    fdflags = fcntl(pidfd, F_GETFD);
    closed = close(pidfd);
  }
  printf("{\"probe\":\"peer\",\"step\":\"%s\",\"opt\":\"SO_PEERPIDFD\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\","
         "\"len\":%u,\"peer_alive\":%d,\"closed_rc\":%d,\"fdflags\":%d,\"pidfd_link\":\"%s\"}\n",
         tag, rc, e, errname(e), (unsigned)pl, alive, closed, fdflags, linkbuf);

  gid_t g[128];
  socklen_t gl = sizeof g;
  memset(g, 0, sizeof g);
  errno = 0;
  rc = getsockopt(fd, SOL_SOCKET, SO_PEERGROUPS, g, &gl);
  e = errno;
  printf("{\"probe\":\"peer\",\"step\":\"%s\",\"opt\":\"SO_PEERGROUPS\",\"rc\":%d,\"errno\":%d,\"err\":\"%s\","
         "\"len\":%u,\"ngroups\":%u,\"gids\":[",
         tag, rc, e, errname(e), (unsigned)gl, (unsigned)(gl / sizeof(gid_t)));
  if (rc == 0) {
    unsigned n = gl / sizeof(gid_t);
    if (n > 16) n = 16;
    for (unsigned i = 0; i < n; i++) printf("%s%u", i ? "," : "", (unsigned)g[i]);
  }
  printf("]}\n");
}

static int make_listener(char *path, size_t n) {
  int fd = socket(AF_UNIX, SOCK_STREAM, 0);
  struct sockaddr_un a;
  memset(&a, 0, sizeof a);
  a.sun_family = AF_UNIX;
  snprintf(path, n, "/tmp/p4-sock-%d", (int)getpid());
  unlink(path);
  strncpy(a.sun_path, path, sizeof a.sun_path - 1);
  if (bind(fd, (struct sockaddr *)&a, sizeof a) != 0) { perror("bind"); exit(1); }
  if (listen(fd, 4) != 0) { perror("listen"); exit(1); }
  return fd;
}

int main(void) {
  struct utsname un;
  uname(&un);
  printf("{\"probe\":\"peer\",\"step\":\"env\",\"sysname\":\"%s\",\"release\":\"%s\",\"machine\":\"%s\","
         "\"uid\":%u,\"gid\":%u,\"ngroups\":%d,\"getpid\":%d}\n",
         un.sysname, un.release, un.machine, (unsigned)getuid(), (unsigned)getgid(),
         (int)getgroups(0, NULL), (int)getpid());

  /* 1. stream socketpair, peer = self */
  int sv[2];
  if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv) != 0) { perror("socketpair"); return 1; }
  describe(sv[0], "stream_socketpair_self");
  close(sv[1]);
  describe(sv[0], "stream_socketpair_after_peer_close");
  close(sv[0]);

  /* 2. fork child that stays alive as the peer */
  if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv) != 0) { perror("socketpair"); return 1; }
  pid_t ch = fork();
  if (ch == 0) {
    close(sv[0]);
    if (write(sv[1], "x", 1) != 1) _exit(2);
    pause();
    _exit(0);
  }
  close(sv[1]);
  char b;
  if (read(sv[0], &b, 1) != 1) { perror("read"); return 1; }
  char tag[64];
  printf("{\"probe\":\"peer\",\"step\":\"env\",\"child_pid\":%d}\n", (int)ch);
  describe(sv[0], "stream_socketpair_child_alive");
  kill(ch, SIGKILL);
  waitpid(ch, NULL, 0);
  describe(sv[0], "stream_socketpair_child_exited");
  close(sv[0]);

  /* 3. accepted stream socket */
  char path[108];
  int lfd = make_listener(path, sizeof path);
  int cfd = socket(AF_UNIX, SOCK_STREAM, 0);
  struct sockaddr_un a;
  memset(&a, 0, sizeof a);
  a.sun_family = AF_UNIX;
  strncpy(a.sun_path, path, sizeof a.sun_path - 1);
  if (connect(cfd, (struct sockaddr *)&a, sizeof a) != 0) { perror("connect"); return 1; }
  int afd = accept(lfd, NULL, NULL);
  describe(afd, "stream_accepted_same_process");
  close(cfd);
  describe(afd, "stream_accepted_after_client_close");
  close(afd);
  close(lfd);
  unlink(path);

  /* 3b. accepted stream whose peer is a DIFFERENT process, then that peer is killed */
  lfd = make_listener(path, sizeof path);
  ch = fork();
  if (ch == 0) {
    /* child: connect, send a byte, wait to be killed */
    int cc = socket(AF_UNIX, SOCK_STREAM, 0);
    struct sockaddr_un ca;
    memset(&ca, 0, sizeof ca);
    ca.sun_family = AF_UNIX;
    strncpy(ca.sun_path, path, sizeof ca.sun_path - 1);
    if (connect(cc, (struct sockaddr *)&ca, sizeof ca) != 0) _exit(3);
    if (write(cc, "y", 1) != 1) _exit(4);
    pause();
    _exit(0);
  }
  afd = accept(lfd, NULL, NULL);
  {
    char y;
    if (read(afd, &y, 1) != 1) { perror("read accept"); return 1; }
  }
  int kept_pidfd = -1;
  {
    socklen_t kl = sizeof kept_pidfd;
    if (getsockopt(afd, SOL_SOCKET, SO_PEERPIDFD, &kept_pidfd, &kl) != 0) kept_pidfd = -1;
  }
  printf("{\"probe\":\"peer\",\"step\":\"env\",\"cross_proc_child_pid\":%d}\n", (int)ch);
  describe(afd, "accepted_cross_process_child_alive");
  kill(ch, SIGKILL);
  waitpid(ch, NULL, 0);
  describe(afd, "accepted_cross_process_child_exited");
  if (kept_pidfd >= 0) {
    long r = syscall(SYS_pidfd_send_signal, kept_pidfd, 0, NULL, 0);
    int pe = errno;
    /* pidfd_send_signal still valid after the peer was reaped? also try SIGTERM */
    errno = 0;
    long r2 = syscall(SYS_pidfd_send_signal, kept_pidfd, SIGTERM, NULL, 0);
    int pe2 = errno;
    printf("{\"probe\":\"peer\",\"step\":\"accepted_cross_process_child_exited\",\"opt\":\"pidfd_kept_send_signal\","
           "\"sig0_rc\":%ld,\"sig0_errno\":%d,\"sig0_err\":\"%s\",\"sigterm_rc\":%ld,\"sigterm_errno\":%d,"
           "\"sigterm_err\":\"%s\"}\n", r, pe, errname(pe), r2, pe2, errname(pe2));
    close(kept_pidfd);
  }
  close(afd);
  close(lfd);
  unlink(path);

  /* 4. dgram socketpair */
  if (socketpair(AF_UNIX, SOCK_DGRAM, 0, sv) == 0) {
    describe(sv[0], "dgram_socketpair");
    close(sv[0]);
    close(sv[1]);
  }

  /* 5. unconnected sockets */
  int d = socket(AF_UNIX, SOCK_DGRAM, 0);
  describe(d, "dgram_unconnected");
  close(d);
  int s = socket(AF_UNIX, SOCK_STREAM, 0);
  describe(s, "stream_unconnected");
  close(s);
  return 0;
}
