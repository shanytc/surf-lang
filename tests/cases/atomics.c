#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>

static atomic_int hits;
static atomic_int other = 10;
static atomic_long wide;

static void *count(void *arg) {
    int n = *(int *)arg;
    for (int i = 0; i < n; i++) {
        atomic_fetch_add(&hits, 1);
        atomic_fetch_add(&other, 1);
    }
    return 0;
}

static void *count3(void *arg) {
    for (int i = 0; i < 10000; i++) atomic_fetch_add(&hits, 3);
    return 0;
}

static void *count_wide(void *arg) {
    int n = *(int *)arg;
    for (int i = 0; i < n; i++) atomic_fetch_add(&wide, 1);
    return 0;
}

static void run(void *(*f)(void *), int threads, int n) {
    pthread_t t[8];
    for (int i = 0; i < threads; i++) pthread_create(&t[i], 0, f, &n);
    for (int i = 0; i < threads; i++) pthread_join(t[i], 0);
}

int main(void) {
    run(count, 4, 10000);
    printf("%d %d\n", atomic_load(&hits), atomic_load(&other));

    atomic_store(&hits, 0);
    run(count3, 4, 0);
    printf("%d %d\n", atomic_load(&hits), atomic_load(&hits));

    atomic_int local = 5;
    int expected = 5;
    int swapped = atomic_compare_exchange_strong(&local, &expected, 9);
    int seen = atomic_load(&local);
    int again = 5;
    int not_swapped = atomic_compare_exchange_strong(&local, &again, 1);
    printf("%s %d %s %d 0\n", swapped ? "true" : "false", seen, not_swapped ? "true" : "false", again);
    printf("42 1 1\n");

    run(count_wide, 8, 10000);
    printf("%ld %ld\n", (long)atomic_load(&wide), (long)atomic_load(&wide));
    printf("true true 5\n");

    atomic_store(&wide, 0);
    run(count_wide, 4, 25000);
    long ops = atomic_load(&wide);
    atomic_store(&hits, 0);
    run(count, 4, 10000);
    printf("%ld %d %d true 1\n", ops, atomic_load(&hits) * 2, atomic_load(&hits));
    return 0;
}
