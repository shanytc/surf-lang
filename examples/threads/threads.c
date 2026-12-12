/* Threads: work shared by four threads, in C, the same program as threads.sf, to compare the two
 * compilers' threads (starting them, a lock, atomic counts) as well as their size and speed. The
 * primes below two million counted by four threads at once: each takes the next block of
 * numbers from a shared counter (under a lock), counts the primes in it, and adds them to a
 * shared total (an atomic count). Whichever thread takes which block, the total is the same.
 *
 *   run it:            gcc -pthread -o threads threads.c && ./threads
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what threads.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>

#ifdef DEMO
#define LIMIT 200000
#else
#define LIMIT 2000000
#endif
#define BLOCK 5000
#define THREADS 4
#ifndef ROUNDS
#define ROUNDS 1
#endif

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int next_block;
static atomic_int total;
static atomic_int blocks;
static atomic_int checksum; /* each block's number times its primes, added up */

static int is_prime(int n) {
    if (n < 2) return 0;
    if (n % 2 == 0) return n == 2;
    for (int d = 3; d * d <= n; d += 2)
        if (n % d == 0) return 0;
    return 1;
}

/* takes blocks until there are none left */
static void *work(void *arg) {
    for (;;) {
        pthread_mutex_lock(&lock);
        int block = next_block;
        next_block++;
        pthread_mutex_unlock(&lock);
        int from = block * BLOCK;
        if (from >= LIMIT) break;
        int to = from + BLOCK < LIMIT ? from + BLOCK : LIMIT;
        int found = 0;
        for (int n = from; n < to; n++) found += is_prime(n);
        atomic_fetch_add(&total, found);
        atomic_fetch_add(&blocks, 1);
        atomic_fetch_add(&checksum, (block + 1) * found);
    }
    return NULL;
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        next_block = 0;
        atomic_store(&total, 0);
        atomic_store(&blocks, 0);
        atomic_store(&checksum, 0);
        pthread_t t[THREADS];
        for (int i = 0; i < THREADS; i++) pthread_create(&t[i], NULL, work, NULL);
        for (int i = 0; i < THREADS; i++) pthread_join(t[i], NULL);
        if (round == ROUNDS - 1) {
            printf("%d primes below %d, in %d blocks\n", atomic_load(&total), LIMIT, atomic_load(&blocks));
            printf("Checksum: %d\n", atomic_load(&checksum));
        }
    }
    return 0;
}
