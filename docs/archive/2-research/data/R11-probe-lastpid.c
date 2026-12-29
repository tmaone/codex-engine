/* R11 last_pid probe: is LOCAL_PEERTOKEN/LOCAL_PEERPID a connect-time record or a
 * lookup of the peer socket's last_pid at call time?
 * Setup: listener; client process C connects, sends "a". C forks child D which
 * writes "b" on the inherited fd, then D exits. The server samples
 * LOCAL_PEERTOKEN / LOCAL_PEERPID after each step.
 * If the values follow the most recent writer (D, then a dead pid -> EINVAL),
 * the option is a lookup, not a connect-time attestation.
 * Build: clang -O2 -o r11_lastpid r11_lastpid.c
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <unistd.h>
#include <stdint.h>
#include <signal.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>

static void sample(int fd, const char *when) {
    int32_t pid = -1; socklen_t l = sizeof pid;
    errno = 0;
    int rc = getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &pid, &l);
    int ep = errno;
    unsigned char tok[64]; memset(tok, 0xAA, sizeof tok); socklen_t tl = sizeof tok;
    errno = 0;
    int rt = getsockopt(fd, SOL_LOCAL, LOCAL_PEERTOKEN, tok, &tl);
    int et = errno;
    uint32_t t[8]; if (rt == 0 && tl >= 32) memcpy(t, tok, 32);
    printf("{\"when\":\"%s\",\"peerpid_rc\":%d,\"peerpid\":%d,\"peerpid_errno\":\"%s\","
           "\"token_rc\":%d,\"token_errno\":\"%s\",\"token_pid\":%u,\"token_pidversion\":%u,\"token_euid\":%u}\n",
           when, rc, pid, rc ? strerror(ep) : "ok", rt, rt ? strerror(et) : "ok",
           rt == 0 ? t[5] : 0, rt == 0 ? t[7] : 0, rt == 0 ? t[1] : 0);
}

int main(void) {
    const char *dir = getenv("R11_SCRATCH"); if (!dir) dir = ".";
    char path[512]; snprintf(path, sizeof path, "%s/lastpid.sock", dir);
    unlink(path);
    int ls = socket(AF_UNIX, SOCK_STREAM, 0);
    struct sockaddr_un su; memset(&su, 0, sizeof su);
    su.sun_family = AF_UNIX; snprintf(su.sun_path, sizeof su.sun_path, "%s", path);
    bind(ls, (struct sockaddr *)&su, sizeof su); listen(ls, 4);
    printf("{\"probe\":\"R11-lastpid\",\"date\":\"2026-12-22\",\"server_pid\":%d}\n", getpid());

    int client = fork();
    if (client == 0) {
        int cs = socket(AF_UNIX, SOCK_STREAM, 0);
        connect(cs, (struct sockaddr *)&su, sizeof su);
        write(cs, "a", 1);
        sleep(1);
        pid_t d = fork();
        if (d == 0) {
            sleep(1);
            write(cs, "b", 1);          /* child D writes on the inherited fd */
            sleep(3);
            _exit(0);
        }
        sleep(6);
        _exit(0);
    }
    int as = accept(ls, NULL, NULL);
    printf("{\"accepted_peer_pid\":%d}\n", client);
    char b[8];
    read(as, b, 1); sample(as, "after_client_first_write");
    sleep(2);
    read(as, b, 1); sample(as, "after_child_second_write");
    sleep(4); sample(as, "after_child_exited");
    sleep(2); sample(as, "after_child_reaped_by_init");
    kill(client, SIGKILL); waitpid(client, NULL, 0);
    close(as); close(ls); unlink(path);
    return 0;
}
