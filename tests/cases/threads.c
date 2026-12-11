#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct point { int x, y; };

static int sum_to(int n) {
    int total = 0;
    for (int i = 0; i < n; i++) total += i;
    return total;
}

static int steps(int n) {
    int count = 0;
    while (n != 1) {
        n = n % 2 == 0 ? n / 2 : 3 * n + 1;
        count++;
    }
    return count;
}

/* each thread's work: what it's given and what it gives, in one place */
struct job { int n; long result; char text[32]; struct point point; int list[4]; const char *shared; };

static void *sum_job(void *arg) { struct job *j = arg; j->result = sum_to(j->n); return 0; }
static void *name_job(void *arg) { struct job *j = arg; sprintf(j->text, "%s %d", "worker", 7); return 0; }
static void *point_job(void *arg) { struct job *j = arg; j->point.x = 3; j->point.y = 4; return 0; }
static void *list_job(void *arg) {
    struct job *j = arg;
    j->list[0] = 1; j->list[1] = 2; j->list[2] = 3; j->list[3] = sum_to(5);
    return 0;
}
static void *steps_job(void *arg) { struct job *j = arg; j->result = steps(j->n); return 0; }
static void *talk_job(void *arg) { printf("hello from a thread\n"); return 0; }
static void *churn_job(void *arg) {
    struct job *j = arg;
    long kept = 0;
    for (int i = 0; i < 50000; i++) kept += (long)strlen(j->shared);
    j->result = kept;
    return 0;
}

static pthread_t start(void *(*f)(void *), struct job *j) {
    pthread_t t;
    pthread_create(&t, 0, f, j);
    return t;
}

int main(void) {
    struct job a = {1000}, b = {2000};
    pthread_t ta = start(sum_job, &a), tb = start(sum_job, &b);
    pthread_join(ta, 0);
    pthread_join(tb, 0);
    printf("%ld\n", a.result + b.result);

    struct job s = {0};
    pthread_join(start(name_job, &s), 0);
    printf("%s\n", s.text);

    printf("%.1f\n", 1.5 * 4.0);

    struct job p = {0};
    pthread_join(start(point_job, &p), 0);
    printf("%d\n", p.point.x * 10 + p.point.y);

    struct job l = {0};
    pthread_join(start(list_job, &l), 0);
    printf("[%d, %d, %d, %d]\n", l.list[0], l.list[1], l.list[2], l.list[3]);

    printf("z\n");

    struct job many[8];
    pthread_t threads[8];
    for (int k = 0; k < 8; k++) {
        many[k].n = 27 + k;
        threads[k] = start(steps_job, &many[k]);
    }
    for (int k = 0; k < 8; k++) {
        pthread_join(threads[k], 0);
        printf("%ld\n", many[k].result);
    }

    pthread_join(start(talk_job, 0), 0);

    printf("%ld\n", a.result);

    char shared[32];
    sprintf(shared, "shared %d", 42);
    struct job holders[4];
    pthread_t held[4];
    for (int k = 0; k < 4; k++) {
        holders[k].shared = shared;
        held[k] = start(churn_job, &holders[k]);
    }
    long total = 0;
    for (int k = 0; k < 4; k++) {
        pthread_join(held[k], 0);
        total += holders[k].result;
    }
    printf("%ld\n", total);
    printf("%s\n", shared);
    return 0;
}
