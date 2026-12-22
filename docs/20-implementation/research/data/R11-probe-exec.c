/* R11 exec-cost probe: times a list of commands, records stdout bytes.
 * Usage: ./r11_exec <reps> <outdir> label::command [label::command ...]
 * label ending in "!" writes the first rep's stdout to <outdir>/<label>.out.
 * Emits one JSON line per rep and one summary line (min/median/max ms) per command.
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <time.h>
#include <sys/wait.h>
#include <sys/time.h>

static double now_ms(void) { struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts); return ts.tv_sec * 1000.0 + ts.tv_nsec / 1e6; }
static int cmpd(const void *a, const void *b) { double x = *(const double *)a, y = *(const double *)b; return x < y ? -1 : x > y; }

int main(int argc, char **argv) {
    if (argc < 4) { fprintf(stderr, "usage: r11_exec reps outdir label::cmd ...\n"); return 2; }
    int reps = atoi(argv[1]);
    const char *outdir = argv[2];
    for (int i = 3; i < argc; i++) {
        char *arg = strdup(argv[i]);
        char *sep = strstr(arg, "::");
        if (!sep) continue;
        *sep = 0;
        char *label = arg, *cmd = sep + 2;
        char suffix = 0; size_t ll = strlen(label);
        if (ll && label[ll-1] == '!') { suffix = '!'; label[ll-1] = 0; }
        double *ms = calloc((size_t)reps, sizeof(double));
        size_t bytes0 = 0; int exit0 = 0;
        for (int r = 0; r < reps; r++) {
            int pfd[2]; pipe(pfd);
            double t0 = now_ms();
            pid_t pid = fork();
            if (pid == 0) { dup2(pfd[1], 1); close(pfd[0]); close(pfd[1]); execl("/bin/sh", "sh", "-c", cmd, (char *)NULL); _exit(127); }
            close(pfd[1]);
            size_t total = 0; char buf[65536]; FILE *save = NULL; char opath[1024];
            if (r == 0 && suffix == '!') { snprintf(opath, sizeof opath, "%s/%s.out", outdir, label); save = fopen(opath, "w"); }
            ssize_t n;
            while ((n = read(pfd[0], buf, sizeof buf)) > 0) { total += (size_t)n; if (save) fwrite(buf, 1, (size_t)n, save); }
            close(pfd[0]);
            int st = 0; waitpid(pid, &st, 0);
            ms[r] = now_ms() - t0;
            if (r == 0) { bytes0 = total; exit0 = WIFEXITED(st) ? WEXITSTATUS(st) : -1; }
            if (save) fclose(save);
        }
        qsort(ms, (size_t)reps, sizeof(double), cmpd);
        printf("{\"label\":\"%s\",\"reps\":%d,\"min_ms\":%.2f,\"median_ms\":%.2f,\"max_ms\":%.2f,\"bytes\":%zu,\"exit\":%d}\n",
               label, reps, ms[0], ms[reps/2], ms[reps-1], bytes0, exit0);
        fflush(stdout);
        free(ms); free(arg);
    }
    return 0;
}
