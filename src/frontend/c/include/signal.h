#pragma once
typedef int sig_atomic_t;
#define SIGINT 2
#define SIGILL 4
#define SIGFPE 8
#define SIGSEGV 11
#define SIGTERM 15
#ifdef _WIN32
#define SIGABRT 22
#else
#define SIGABRT 6
#endif
#define SIG_DFL ((void (*)(int))0)
#define SIG_IGN ((void (*)(int))1)
#define SIG_ERR ((void (*)(int))-1)
void (*signal(int which, void (*f)(int)))(int);
int raise(int which);
