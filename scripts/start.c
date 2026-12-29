/* start SAID PROGRAM ...: runs the program; SAID gets its nanoseconds, the most memory it held (KB), how it ended, and
   the microseconds of processor time. No C library: Linux counts what a process held before it became the program, too.
   Made with -DHELD it says what the program holds as it ends, page by page: Linux's count of the most leaves out up to
   256 KB of each kind for each processor. */
#include <sys/resource.h>
#include <time.h>
#include <sys/syscall.h>
static long ask(long n, long a, long b, long c, long d) {
    register long r10 __asm__("r10") = d;
    __asm__ volatile("syscall" : "+a"(n) : "D"(a), "S"(b), "d"(c), "r"(r10) : "rcx", "r11", "memory");
    return n;
}
static char *put(char *to, long n) {
    char all[24];
    int i = 24;
    do all[--i] = '0' + n % 10; while (n /= 10);
    while (i < 24) *to++ = all[i++];
    *to++ = ' ';
    return to;
}
__attribute__((used)) static void go(long *at) {
    long n = at[0];
    char **a = (char **)(at + 1), text[128], *to = text;
    struct timespec from, till;
    struct rusage u;
    int how = 0;
    ask(SYS_clock_gettime, 1, (long)&from, 0, 0);
    long p = ask(SYS_vfork, 0, 0, 0, 0);
    if (p == 0) {
#ifdef HELD
        ask(SYS_ptrace, 0, 0, 0, 0); /* PTRACE_TRACEME */
#endif
        ask(SYS_execve, (long)a[2], (long)(a + 2), (long)(a + n + 1), 0);
        ask(SYS_exit, 127, 0, 0, 0);
    }
    ask(SYS_wait4, p, (long)&how, 0, (long)&u);
#ifdef HELD
    static char name[64], all[4096];
    long held = 0;
    ask(SYS_ptrace, 0x4200, p, 0, 0x40); /* PTRACE_SETOPTIONS, PTRACE_O_TRACEEXIT */
    for (long with = 0; (how & 0xff) == 0x7f; ask(SYS_ptrace, 7, p, 0, with), ask(SYS_wait4, p, (long)&how, 0, (long)&u)) {
        with = how >> 8 & 0xff;
        if (with == 5) with = 0; /* (SIGTRAP: it has become the program, or it ends) */
        if (how >> 16 != 6) continue; /* PTRACE_EVENT_EXIT */
        char *n = name;
        for (const char *c = "/proc/"; *c;) *n++ = *c++;
        n = put(n, p) - 1;
        for (const char *c = "/smaps_rollup"; *c;) *n++ = *c++;
        long file = ask(SYS_open, (long)name, 0, 0, 0), size = ask(SYS_read, file, (long)all, 4095, 0);
        ask(SYS_close, file, 0, 0, 0);
        for (long i = 0; i + 4 < size; i++) if (all[i] == '\n' && all[i + 1] == 'R' && all[i + 2] == 's' && all[i + 3] == 's') {
            for (i += 4; all[i] != 'k'; i++) if (all[i] >= '0' && all[i] <= '9') held = held * 10 + all[i] - '0';
            break;
        }
    }
    if (held > u.ru_maxrss) u.ru_maxrss = held;
#endif
    ask(SYS_clock_gettime, 1, (long)&till, 0, 0);
    to = put(to, (till.tv_sec - from.tv_sec) * 1000000000 + till.tv_nsec - from.tv_nsec);
    to = put(to, u.ru_maxrss);
    to = put(to, how);
    to = put(to, (u.ru_utime.tv_sec + u.ru_stime.tv_sec) * 1000000 + u.ru_utime.tv_usec + u.ru_stime.tv_usec);
    long said = ask(SYS_open, (long)a[1], 01101, 0644, 0);
    ask(SYS_write, said, (long)text, to - text, 0);
    ask(SYS_exit, 0, 0, 0, 0);
}
__asm__(".globl _start\n_start:\nmov %rsp, %rdi\nand $-16, %rsp\ncall go\n");
