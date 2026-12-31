#pragma once
#include <stddef.h>
#ifdef _WIN32
typedef long _off_t;
typedef long off_t;
typedef unsigned short _ino_t;
typedef unsigned int _dev_t;
typedef long long ssize_t;
#else
typedef long off_t;
typedef long ssize_t;
typedef int pid_t;
typedef unsigned uid_t;
typedef unsigned gid_t;
typedef unsigned mode_t;
#endif
