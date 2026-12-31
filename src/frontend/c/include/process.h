#pragma once
#include <stdint.h>
#ifdef _WIN32
uintptr_t _beginthreadex(void *security, unsigned stack, unsigned (__stdcall *start)(void *), void *given, unsigned how, unsigned *id);
void _endthreadex(unsigned code);
int _getpid(void);
#define getpid _getpid
#endif
