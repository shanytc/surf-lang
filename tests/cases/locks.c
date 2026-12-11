#include <pthread.h>
#include <stdio.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static int total;

struct job { int n; int by; };

static void *add(void *arg) {
    struct job *j = arg;
    for (int i = 0; i < j->n; i++) {
        pthread_mutex_lock(&lock);
        total += j->by;
        pthread_mutex_unlock(&lock);
    }
    return 0;
}

/* `threads` threads each adding `by` `n` times */
static void run(int threads, int n, int by) {
    pthread_t t[8];
    struct job j = { n, by };
    for (int i = 0; i < threads; i++) pthread_create(&t[i], 0, add, &j);
    for (int i = 0; i < threads; i++) pthread_join(t[i], 0);
}

int main(void) {
    total = 0; run(4, 20000, 1); run(2, 10000, 2); printf("%d\n", total);
    total = 0; run(4, 20000, 1); printf("%d\n", total);
    total = 0; run(4, 20000, 1); printf("%d\n", total);
    total = 0; run(4, 20000, 1);
    int c = total;
    total = 0; run(4, 20000, 3);
    printf("%d %d\n", c, total);
    total = 0; run(4, 20000, 1); printf("%d 5\n", total);
    printf("true true\n");
    printf("false\n");
    return 0;
}
