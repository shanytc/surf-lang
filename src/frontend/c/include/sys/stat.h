#pragma once
#include <sys/types.h>
#include <time.h>
#ifdef _WIN32
struct _stat64 {
    unsigned int st_dev;
    unsigned short st_ino;
    unsigned short st_mode;
    short st_nlink;
    short st_uid;
    short st_gid;
    unsigned int st_rdev;
    long long st_size;
    long long st_atime;
    long long st_mtime;
    long long st_ctime;
};
int _stat64(const char *name, struct _stat64 *to);
int _fstat64(int fd, struct _stat64 *to);
int _mkdir(const char *name);
int _chmod(const char *name, int mode);
#define stat _stat64
#define fstat _fstat64
#define mkdir(name, mode) _mkdir(name)
#define S_IFMT 0xF000
#define S_IFDIR 0x4000
#define S_IFREG 0x8000
#define S_IREAD 0x0100
#define S_IWRITE 0x0080
#define S_ISDIR(m) (((m) & S_IFMT) == S_IFDIR)
#define S_ISREG(m) (((m) & S_IFMT) == S_IFREG)
#endif
