// External macOS sampler. Never linked into the app. One process per CSV.
// ri_pkg_idle_wkups counts package-idle wakeups, not every timer or callback.
#include <errno.h>
#include <inttypes.h>
#include <libproc.h>
#include <limits.h>
#include <mach/mach_time.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <time.h>

static int positive(const char *text, int max) {
    char *end = NULL;
    errno = 0;
    long n = strtol(text, &end, 10);
    if (errno || *end || n < 1 || n > max) {
        fprintf(stderr, "Expected integer in 1..%d\n", max);
        exit(2);
    }
    return (int)n;
}

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: sample PID INTERVALS SECONDS_PER_INTERVAL\n");
        return 2;
    }
    int pid = positive(argv[1], INT_MAX);
    int intervals = positive(argv[2], 100000);
    int seconds = positive(argv[3], 3600);
    mach_timebase_info_data_t tb;
    if (mach_timebase_info(&tb) != 0 || !tb.denom) return 1;
    const double ms = (double)tb.numer / tb.denom / 1e6;
    struct rusage_info_v2 previous = {0};
    uint64_t start = 0, last = 0;
    puts("pid,elapsed_ms,physical_bytes,rss_bytes,cpu_user_ms,cpu_system_ms,cpu_pct_one_core,package_idle_wakeups");
    for (int i = 0; i <= intervals; ++i) {
        struct rusage_info_v2 u = {0};
        if (proc_pid_rusage(pid, RUSAGE_INFO_V2, (rusage_info_t *)&u) != 0) {
            perror("proc_pid_rusage");
            return 1;
        }
        uint64_t now = mach_absolute_time();
        if (!i) start = now;
        else if (u.ri_proc_start_abstime != previous.ri_proc_start_abstime ||
                 now <= last || u.ri_user_time < previous.ri_user_time ||
                 u.ri_system_time < previous.ri_system_time ||
                 u.ri_pkg_idle_wkups < previous.ri_pkg_idle_wkups) {
            fputs("Process or counters changed. Discard incomplete pass.\n",stderr);
            return 1;
        }
        printf("%d,%.4f,%" PRIu64 ",%" PRIu64 ",",pid,(now-start)*ms,
               (uint64_t)u.ri_phys_footprint,(uint64_t)u.ri_resident_size);
        if (!i) puts(",,,");
        else {
            double user = (u.ri_user_time-previous.ri_user_time)*ms;
            double sys = (u.ri_system_time-previous.ri_system_time)*ms;
            printf("%.6f,%.6f,%.6f,%" PRIu64 "\n",user,sys,
                   100.0*(user+sys)/((now-last)*ms),
                   (uint64_t)(u.ri_pkg_idle_wkups-previous.ri_pkg_idle_wkups));
        }
        if (fflush(stdout) != 0) return 1;
        previous = u;
        last = now;
        if (i != intervals) {
            struct timespec delay = {seconds, 0};
            while (nanosleep(&delay, &delay) != 0) if (errno != EINTR) return 1;
        }
    }
    return 0;
}
