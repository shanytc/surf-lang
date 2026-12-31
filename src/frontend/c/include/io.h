#pragma once
#include <stdint.h>
#include <stddef.h>
#ifdef _WIN32
struct _finddata_t {
    unsigned attrib;
    long long time_create;
    long long time_access;
    long long time_write;
    unsigned long size;
    char name[260];
};
int _open(const char *name, int how, ...);
int _close(int fd);
int _read(int fd, void *to, unsigned size);
int _write(int fd, const void *from, unsigned size);
long _lseek(int fd, long to, int from);
long long _lseeki64(int fd, long long to, int from);
int _isatty(int fd);
int _setmode(int fd, int mode);
int _access(const char *name, int how);
int _unlink(const char *name);
int _dup(int fd);
int _dup2(int fd, int to);
intptr_t _get_osfhandle(int fd);
int _open_osfhandle(intptr_t handle, int how);
#define isatty _isatty
#define access _access
#define unlink _unlink
#endif
