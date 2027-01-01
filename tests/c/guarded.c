// Numbers that several threads change, each while it holds a lock: what one thread left there is what the next one has to find,
// though nothing says so but the lock.
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>

#define EACH 30000
static atomic_flag gate = ATOMIC_FLAG_INIT;
static _Atomic int turn;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int whole, by_mutex, in_turn;
static unsigned int positive;
static long long wide, wide_by_mutex, wide_in_turn;
static uint64_t wide_positive;

static void *by_flag(void *arg) {
    int k = *(int *)arg;
    for (int i = 0; i < EACH; i++) {
        while (atomic_flag_test_and_set(&gate)) {}
        whole += k;
        wide += k;
        positive += 1u;
        wide_positive += i;
        atomic_flag_clear(&gate);
    }
    return 0;
}

static void *with_mutex(void *arg) {
    int k = *(int *)arg;
    for (int i = 0; i < EACH; i++) {
        pthread_mutex_lock(&lock);
        by_mutex += k;
        wide_by_mutex += k;
        pthread_mutex_unlock(&lock);
    }
    return 0;
}

// (two threads, one after the other, each telling the other that it's done)
static void *taking_turns(void *arg) {
    int me = *(int *)arg & 1;
    for (int i = 0; i < 2000; i++) {
        while (atomic_load(&turn) != me) {}
        in_turn = in_turn * 3 + me + 1;
        wide_in_turn = wide_in_turn * 5 + me + 1;
        atomic_store(&turn, 1 - me);
    }
    return 0;
}

// (read in a small function: it has to be read again each time all the same)
static volatile int seen;
static atomic_int flag;
static volatile long long far;
static _Atomic long long far_flag;
static int is_seen(void) { return seen; }
static int is_set(void) { return atomic_load(&flag); }
static int more_than(int n) { return far > n; }
static long long three_of_them(void) { long long t = 0; for (int i = 0; i < 3; i++) t += atomic_load(&far_flag); return t; }
static void a_while(void) { for (volatile int i = 0; i < 500000; i++) {} }
static void *one_by_one(void *arg) {
    a_while(); seen = 1;
    a_while(); atomic_store(&flag, 1);
    a_while(); far = 50;
    a_while(); atomic_store(&far_flag, 7);
    return arg;
}

static void all(void *(*what)(void *), int n) {
    pthread_t threads[4];
    int ks[4] = {1, 2, 3, 4};
    for (int i = 0; i < n; i++) pthread_create(&threads[i], 0, what, &ks[i]);
    for (int i = 0; i < n; i++) pthread_join(threads[i], 0);
}

int main(void) {
    all(by_flag, 4);
    all(with_mutex, 4);
    all(taking_turns, 2);
    int three = 0;
    long long five = 0;
    for (int i = 0; i < 2000; i++) {
        three = (int)((unsigned)three * 3 + 1), three = (int)((unsigned)three * 3 + 2);
        five = (long long)((uint64_t)five * 5 + 1), five = (long long)((uint64_t)five * 5 + 2);
    }
    if (whole != EACH * 10) printf("whole %d\n", whole);
    if (wide != EACH * 10) printf("wide is wrong\n");
    if (positive != EACH * 4) printf("positive %u\n", positive);
    if (wide_positive != (uint64_t)EACH * (EACH - 1) * 2) printf("wide_positive is wrong\n");
    if (by_mutex != EACH * 10) printf("by_mutex %d\n", by_mutex);
    if (wide_by_mutex != EACH * 10) printf("wide_by_mutex is wrong\n");
    if (in_turn != three) printf("in_turn %d %d\n", in_turn, three);
    if (wide_in_turn != five) printf("wide_in_turn is wrong\n");
    printf("%d %lld %u %llu %d %lld\n", whole, wide, positive, (unsigned long long)wide_positive, by_mutex, wide_by_mutex);
    pthread_t last;
    pthread_create(&last, 0, one_by_one, 0);
    while (!is_seen()) {}
    while (!is_set()) {}
    while (!more_than(40)) {}
    while (three_of_them() != 21) {}
    pthread_join(last, 0);
    printf("%d %d %lld %lld\n", seen, atomic_load(&flag), far, (long long)atomic_load(&far_flag));
    return 0;
}
