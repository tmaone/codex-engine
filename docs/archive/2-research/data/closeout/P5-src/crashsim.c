/* Process-crash atomicity test for the §24.5 commit sequence (macOS/APFS).
 * Parent forks a writer that: writes tmp (64 KiB, pattern 'B'+it), fcntl(F_BARRIERFSYNC),
 * renameat(tmp -> target), fsync(parent dir). Parent SIGKILLs the writer at a uniform
 * random delay in [0, max_delay_us], then checks the target file is exactly OLD or NEW,
 * never partial/mixed. Counts outcomes and leaked tmp files.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <signal.h>
#include <sys/wait.h>
#include <sys/time.h>
#include <errno.h>

#define SZ (64 * 1024)

static void fill(unsigned char *b, int it) {
    memset(b, 'A' + (it % 26), SZ);
}

int main(int argc, char **argv) {
    int iters = argc > 1 ? atoi(argv[1]) : 300;
    int max_us = argc > 2 ? atoi(argv[2]) : 3000;
    const char *dir = "/Users/mds/.hermes/cache/scratch/crashsim";
    char target[512], tmp[512];
    snprintf(target, sizeof target, "%s/target.txt", dir);
    snprintf(tmp, sizeof tmp, "%s/target.txt.tmp.%d", dir, getpid());

    unsigned char *oldb = malloc(SZ), *newb = malloc(SZ), *got = malloc(SZ);
    memset(oldb, 'O', SZ);
    int fd = open(target, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    write(fd, oldb, SZ); fsync(fd); close(fd);

    srand(42);
    int c_old = 0, c_new = 0, c_partial = 0, c_leak = 0, c_err = 0;

    for (int it = 0; it < iters; it++) {
        memset(newb, 'A' + (it % 26), SZ);
        pid_t pid = fork();
        if (pid == 0) {
            int t = open(tmp, O_WRONLY | O_CREAT | O_TRUNC, 0644);
            if (t < 0) _exit(11);
            if (write(t, newb, SZ) != SZ) _exit(12);
            if (fcntl(t, F_BARRIERFSYNC) != 0) _exit(13);
            if (renameat(AT_FDCWD, tmp, AT_FDCWD, target) != 0) _exit(14);
            int dfd = open(dir, O_RDONLY);
            fcntl(dfd, F_FULLFSYNC);
            close(dfd);
            _exit(0);
        }
        int us = max_us > 0 ? rand() % max_us : 0;
        usleep(us);
        kill(pid, SIGKILL);
        int st; waitpid(pid, &st, 0);

        fd = open(target, O_RDONLY);
        ssize_t n = read(fd, got, SZ); close(fd);
        int is_old = (n == SZ) && memcmp(got, oldb, SZ) == 0;
        int is_new = (n == SZ) && memcmp(got, newb, SZ) == 0;
        if (is_old) c_old++;
        else if (is_new) { c_new++; memcpy(oldb, newb, SZ); }
        else c_partial++;
        if (access(tmp, F_OK) == 0) { c_leak++; unlink(tmp); }
    }
    printf("{\"iters\":%d,\"max_delay_us\":%d,\"old\":%d,\"new\":%d,\"partial\":%d,\"tmp_leaks\":%d}\n",
           iters, max_us, c_old, c_new, c_partial, c_leak);
    return 0;
}
