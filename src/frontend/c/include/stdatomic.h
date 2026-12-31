#pragma once
#include <stddef.h>
#include <stdint.h>
typedef enum { memory_order_relaxed, memory_order_consume, memory_order_acquire, memory_order_release, memory_order_acq_rel, memory_order_seq_cst } memory_order;
typedef _Atomic _Bool atomic_bool;
typedef _Atomic char atomic_char;
typedef _Atomic signed char atomic_schar;
typedef _Atomic unsigned char atomic_uchar;
typedef _Atomic short atomic_short;
typedef _Atomic unsigned short atomic_ushort;
typedef _Atomic int atomic_int;
typedef _Atomic unsigned atomic_uint;
typedef _Atomic long atomic_long;
typedef _Atomic unsigned long atomic_ulong;
typedef _Atomic long long atomic_llong;
typedef _Atomic unsigned long long atomic_ullong;
typedef _Atomic unsigned short atomic_char16_t;
typedef _Atomic unsigned atomic_char32_t;
typedef _Atomic wchar_t atomic_wchar_t;
typedef _Atomic int32_t atomic_int_least32_t;
typedef _Atomic uint32_t atomic_uint_least32_t;
typedef _Atomic int64_t atomic_int_least64_t;
typedef _Atomic uint64_t atomic_uint_least64_t;
typedef _Atomic intptr_t atomic_intptr_t;
typedef _Atomic uintptr_t atomic_uintptr_t;
typedef _Atomic size_t atomic_size_t;
typedef _Atomic ptrdiff_t atomic_ptrdiff_t;
typedef _Atomic intmax_t atomic_intmax_t;
typedef _Atomic uintmax_t atomic_uintmax_t;
typedef struct { atomic_bool __set; } atomic_flag;
#define ATOMIC_FLAG_INIT {0}
#define ATOMIC_VAR_INIT(x) (x)
#define ATOMIC_BOOL_LOCK_FREE 2
#define ATOMIC_CHAR_LOCK_FREE 2
#define ATOMIC_SHORT_LOCK_FREE 2
#define ATOMIC_INT_LOCK_FREE 2
#define ATOMIC_LONG_LOCK_FREE 2
#define ATOMIC_LLONG_LOCK_FREE 2
#define ATOMIC_POINTER_LOCK_FREE 2
#define kill_dependency(x) (x)
// (each is done as the strictest order asks: right for all of them)
#define atomic_init(p, x) __atomic_store_n(p, x, 5)
#define atomic_is_lock_free(p) ((void)(p), 1)
#define atomic_thread_fence(o) __atomic_thread_fence(o)
#define atomic_signal_fence(o) __atomic_signal_fence(o)
#define atomic_load(p) __atomic_load_n(p, 5)
#define atomic_load_explicit(p, o) __atomic_load_n(p, o)
#define atomic_store(p, x) __atomic_store_n(p, x, 5)
#define atomic_store_explicit(p, x, o) __atomic_store_n(p, x, o)
#define atomic_exchange(p, x) __atomic_exchange_n(p, x, 5)
#define atomic_exchange_explicit(p, x, o) __atomic_exchange_n(p, x, o)
#define atomic_compare_exchange_strong(p, e, x) __atomic_compare_exchange_n(p, e, x, 0, 5, 5)
#define atomic_compare_exchange_weak(p, e, x) __atomic_compare_exchange_n(p, e, x, 1, 5, 5)
#define atomic_compare_exchange_strong_explicit(p, e, x, o, f) __atomic_compare_exchange_n(p, e, x, 0, o, f)
#define atomic_compare_exchange_weak_explicit(p, e, x, o, f) __atomic_compare_exchange_n(p, e, x, 1, o, f)
#define atomic_fetch_add(p, x) __c11_atomic_fetch_add(p, x, 5)
#define atomic_fetch_sub(p, x) __c11_atomic_fetch_sub(p, x, 5)
#define atomic_fetch_and(p, x) __atomic_fetch_and(p, x, 5)
#define atomic_fetch_or(p, x) __atomic_fetch_or(p, x, 5)
#define atomic_fetch_xor(p, x) __atomic_fetch_xor(p, x, 5)
#define atomic_fetch_add_explicit(p, x, o) __c11_atomic_fetch_add(p, x, o)
#define atomic_fetch_sub_explicit(p, x, o) __c11_atomic_fetch_sub(p, x, o)
#define atomic_fetch_and_explicit(p, x, o) __atomic_fetch_and(p, x, o)
#define atomic_fetch_or_explicit(p, x, o) __atomic_fetch_or(p, x, o)
#define atomic_fetch_xor_explicit(p, x, o) __atomic_fetch_xor(p, x, o)
#define atomic_flag_test_and_set(p) __atomic_test_and_set(&(p)->__set, 5)
#define atomic_flag_test_and_set_explicit(p, o) __atomic_test_and_set(&(p)->__set, o)
#define atomic_flag_clear(p) __atomic_clear(&(p)->__set, 5)
#define atomic_flag_clear_explicit(p, o) __atomic_clear(&(p)->__set, o)
