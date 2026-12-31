#pragma once
#include <stddef.h>
#include <time.h>
#define PTHREAD_CREATE_JOINABLE 0
#define PTHREAD_CREATE_DETACHED 1
#define PTHREAD_PROCESS_PRIVATE 0
#define PTHREAD_PROCESS_SHARED 1
#ifdef _WIN32
// (over Windows' own threads, locks and signals; errors are POSIX' numbers)
#include <windows.h>
#include <stdlib.h>
#define PTHREAD_MUTEX_NORMAL 0
#define PTHREAD_MUTEX_ERRORCHECK 1
#define PTHREAD_MUTEX_RECURSIVE 2
#define PTHREAD_MUTEX_DEFAULT PTHREAD_MUTEX_NORMAL
typedef struct __surf_thread {
    HANDLE handle;
    void *(*start)(void *);
    void *value;
    LONG owners;
} *pthread_t;
typedef struct { int detached; size_t stack; } pthread_attr_t;
typedef struct { int kind; } pthread_mutexattr_t;
typedef struct { int unused; } pthread_condattr_t;
typedef struct { SRWLOCK lock; DWORD owner; int depth; int kind; } pthread_mutex_t;
typedef struct { CONDITION_VARIABLE signal; } pthread_cond_t;
typedef struct { LONG state; } pthread_once_t;
typedef DWORD pthread_key_t;
#define PTHREAD_MUTEX_INITIALIZER {{0}, 0, 0, 0}
#define PTHREAD_RECURSIVE_MUTEX_INITIALIZER {{0}, 0, 0, 2}
#define PTHREAD_COND_INITIALIZER {{0}}
#define PTHREAD_ONCE_INIT {0}

static inline void __surf_thread_let_go(pthread_t t) {
    if (InterlockedDecrement(&t->owners) == 0) {
        CloseHandle(t->handle);
        free(t);
    }
}
static DWORD __surf_thread_run(LPVOID given) {
    pthread_t t = given;
    t->value = t->start(t->value);
    __surf_thread_let_go(t);
    return 0;
}
static inline int pthread_create(pthread_t *to, const pthread_attr_t *how, void *(*start)(void *), void *value) {
    pthread_t t = malloc(sizeof *t);
    if (!t) return 11;
    t->start = start;
    t->value = value;
    t->owners = 2;
    t->handle = CreateThread(NULL, how ? how->stack : 0, __surf_thread_run, t, 4, NULL);
    if (!t->handle) {
        free(t);
        return 11;
    }
    *to = t;
    HANDLE handle = t->handle;
    if (how && how->detached) __surf_thread_let_go(t);
    ResumeThread(handle);
    return 0;
}
static inline int pthread_join(pthread_t t, void **value) {
    if (WaitForSingleObject(t->handle, INFINITE) != WAIT_OBJECT_0) return 22;
    if (value) *value = t->value;
    __surf_thread_let_go(t);
    return 0;
}
static inline int pthread_detach(pthread_t t) {
    __surf_thread_let_go(t);
    return 0;
}
static inline int pthread_attr_init(pthread_attr_t *a) { a->detached = 0; a->stack = 0; return 0; }
static inline int pthread_attr_destroy(pthread_attr_t *a) { return 0; }
static inline int pthread_attr_setdetachstate(pthread_attr_t *a, int detached) { a->detached = detached; return 0; }
static inline int pthread_attr_setstacksize(pthread_attr_t *a, size_t size) { a->stack = size; return 0; }

static inline int pthread_mutexattr_init(pthread_mutexattr_t *a) { a->kind = 0; return 0; }
static inline int pthread_mutexattr_destroy(pthread_mutexattr_t *a) { return 0; }
static inline int pthread_mutexattr_settype(pthread_mutexattr_t *a, int kind) { a->kind = kind; return 0; }
static inline int pthread_mutex_init(pthread_mutex_t *m, const pthread_mutexattr_t *a) {
    m->lock.Ptr = 0;
    m->owner = 0;
    m->depth = 0;
    m->kind = a ? a->kind : 0;
    return 0;
}
static inline int pthread_mutex_destroy(pthread_mutex_t *m) { return 0; }
static inline int pthread_mutex_lock(pthread_mutex_t *m) {
    if (m->kind) {
        DWORD self = GetCurrentThreadId();
        if (m->owner == self) {
            if (m->kind == PTHREAD_MUTEX_ERRORCHECK) return 36;
            m->depth++;
            return 0;
        }
        AcquireSRWLockExclusive(&m->lock);
        m->owner = self;
        m->depth = 1;
        return 0;
    }
    AcquireSRWLockExclusive(&m->lock);
    return 0;
}
static inline int pthread_mutex_trylock(pthread_mutex_t *m) {
    if (m->kind) {
        DWORD self = GetCurrentThreadId();
        if (m->owner == self && m->kind == PTHREAD_MUTEX_RECURSIVE) {
            m->depth++;
            return 0;
        }
        if (!TryAcquireSRWLockExclusive(&m->lock)) return 16;
        m->owner = self;
        m->depth = 1;
        return 0;
    }
    return TryAcquireSRWLockExclusive(&m->lock) ? 0 : 16;
}
static inline int pthread_mutex_unlock(pthread_mutex_t *m) {
    if (m->kind) {
        if (m->owner != GetCurrentThreadId()) return 1;
        if (--m->depth) return 0;
        m->owner = 0;
    }
    ReleaseSRWLockExclusive(&m->lock);
    return 0;
}

static inline int pthread_cond_init(pthread_cond_t *c, const pthread_condattr_t *a) { c->signal.Ptr = 0; return 0; }
static inline int pthread_cond_destroy(pthread_cond_t *c) { return 0; }
static inline int pthread_cond_wait(pthread_cond_t *c, pthread_mutex_t *m) {
    DWORD owner = m->owner;
    int depth = m->depth;
    m->owner = 0;
    SleepConditionVariableSRW(&c->signal, &m->lock, INFINITE, 0);
    m->owner = owner;
    m->depth = depth;
    return 0;
}
static inline int pthread_cond_signal(pthread_cond_t *c) { WakeConditionVariable(&c->signal); return 0; }
static inline int pthread_cond_broadcast(pthread_cond_t *c) { WakeAllConditionVariable(&c->signal); return 0; }

static inline int pthread_equal(pthread_t a, pthread_t b) { return a == b; }
static inline int pthread_once(pthread_once_t *once, void (*run)(void)) {
    LONG was = InterlockedCompareExchange(&once->state, 1, 0);
    if (was == 0) {
        run();
        InterlockedExchange(&once->state, 2);
        return 0;
    }
    while (InterlockedCompareExchange(&once->state, 2, 2) != 2) Sleep(0);
    return 0;
}
static inline int pthread_key_create(pthread_key_t *key, void (*end)(void *)) {
    *key = TlsAlloc();
    return *key == 0xFFFFFFFF ? 11 : 0;
}
static inline int pthread_key_delete(pthread_key_t key) { return TlsFree(key) ? 0 : 22; }
static inline void *pthread_getspecific(pthread_key_t key) { return TlsGetValue(key); }
static inline int pthread_setspecific(pthread_key_t key, const void *value) { return TlsSetValue(key, (LPVOID)value) ? 0 : 22; }
#else
typedef unsigned long pthread_t;
typedef union { char __room[56]; long __align; } pthread_attr_t;
typedef union { char __room[40]; long __align; } pthread_mutex_t;
typedef union { char __room[4]; int __align; } pthread_mutexattr_t;
typedef union { char __room[48]; long long __align; } pthread_cond_t;
typedef union { char __room[4]; int __align; } pthread_condattr_t;
typedef int pthread_once_t;
typedef unsigned pthread_key_t;
#define PTHREAD_MUTEX_NORMAL 0
#define PTHREAD_MUTEX_RECURSIVE 1
#define PTHREAD_MUTEX_ERRORCHECK 2
#define PTHREAD_MUTEX_DEFAULT PTHREAD_MUTEX_NORMAL
#define PTHREAD_MUTEX_INITIALIZER {{0}}
#define PTHREAD_COND_INITIALIZER {{0}}
#define PTHREAD_ONCE_INIT 0
int pthread_create(pthread_t *to, const pthread_attr_t *how, void *(*start)(void *), void *value);
int pthread_join(pthread_t t, void **value);
int pthread_detach(pthread_t t);
void pthread_exit(void *value);
pthread_t pthread_self(void);
int pthread_equal(pthread_t a, pthread_t b);
int pthread_attr_init(pthread_attr_t *a);
int pthread_attr_destroy(pthread_attr_t *a);
int pthread_attr_setdetachstate(pthread_attr_t *a, int detached);
int pthread_attr_setstacksize(pthread_attr_t *a, size_t size);
int pthread_mutexattr_init(pthread_mutexattr_t *a);
int pthread_mutexattr_destroy(pthread_mutexattr_t *a);
int pthread_mutexattr_settype(pthread_mutexattr_t *a, int kind);
int pthread_mutex_init(pthread_mutex_t *m, const pthread_mutexattr_t *a);
int pthread_mutex_destroy(pthread_mutex_t *m);
int pthread_mutex_lock(pthread_mutex_t *m);
int pthread_mutex_trylock(pthread_mutex_t *m);
int pthread_mutex_unlock(pthread_mutex_t *m);
int pthread_cond_init(pthread_cond_t *c, const pthread_condattr_t *a);
int pthread_cond_destroy(pthread_cond_t *c);
int pthread_cond_wait(pthread_cond_t *c, pthread_mutex_t *m);
int pthread_cond_timedwait(pthread_cond_t *c, pthread_mutex_t *m, const struct timespec *until);
int pthread_cond_signal(pthread_cond_t *c);
int pthread_cond_broadcast(pthread_cond_t *c);
int pthread_once(pthread_once_t *once, void (*run)(void));
int pthread_key_create(pthread_key_t *key, void (*end)(void *));
int pthread_key_delete(pthread_key_t key);
void *pthread_getspecific(pthread_key_t key);
int pthread_setspecific(pthread_key_t key, const void *value);
#endif
