#pragma once
#define __SURF_TIME_H
#include <stddef.h>
#ifdef _WIN32
typedef long long time_t;
typedef long clock_t;
#define CLOCKS_PER_SEC 1000
#else
typedef long time_t;
typedef long clock_t;
#define CLOCKS_PER_SEC 1000000L
#endif
struct tm {
    int tm_sec;
    int tm_min;
    int tm_hour;
    int tm_mday;
    int tm_mon;
    int tm_year;
    int tm_wday;
    int tm_yday;
    int tm_isdst;
#ifndef _WIN32
    long tm_gmtoff;
    const char *tm_zone;
#endif
};
struct timespec {
    time_t tv_sec;
    long tv_nsec;
};
time_t time(time_t *to);
clock_t clock(void);
double difftime(time_t a, time_t b);
time_t mktime(struct tm *t);
struct tm *gmtime(const time_t *t);
struct tm *localtime(const time_t *t);
size_t strftime(char *to, size_t size, const char *format, const struct tm *t);
char *asctime(const struct tm *t);
char *ctime(const time_t *t);
#ifndef _WIN32
#define CLOCK_REALTIME 0
#define CLOCK_MONOTONIC 1
int clock_gettime(int clock, struct timespec *to);
int nanosleep(const struct timespec *time, struct timespec *left);
#endif
