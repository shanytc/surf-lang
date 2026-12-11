#include <pthread.h>
#include <stdio.h>

struct job { int id; int *out; int x; };

static void *square(void *arg) { struct job *j = arg; j->out[j->id] = j->id * j->id; return 0; }
static void *summed(void *arg) {
    struct job *j = arg;
    int s = 0;
    for (int k = 0; k < 1000; k++) s += k * j->id;
    j->out[j->id] = s;
    return 0;
}
static void *remember(void *arg) { struct job *j = arg; j->out[0] = j->x; return 0; }
static void *cube(void *arg) { struct job *j = arg; j->out[j->id] = j->id * j->id * j->id; return 0; }
static void *tenfold(void *arg) { struct job *j = arg; j->out[j->id] = j->id * 10; return 0; }

int c_squares[4];

static void *c_square(void *arg) {
    int n = *(int *)arg;
    c_squares[n] = n * n + 1;
    return arg;
}

static void *triple(void *arg) {
    static int r;
    r = *(int *)arg * 3;
    return &r;
}

/* each job on its own thread, waited for */
static void run_all(void *(*f)(void *), struct job *jobs, int n) {
    pthread_t t[8];
    for (int i = 0; i < n; i++) pthread_create(&t[i], 0, f, &jobs[i]);
    for (int i = 0; i < n; i++) pthread_join(t[i], 0);
}

static void ints(const int *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf(i ? ", %d" : "%d", a[i]);
    printf("]");
}

int main(void) {
    int squares[6] = {0};
    struct job jobs[8];
    for (int i = 0; i < 6; i++) { jobs[i].id = i; jobs[i].out = squares; }
    run_all(square, jobs, 6);
    ints(squares, 6); printf("\n");

    int sums[4] = {0};
    for (int i = 0; i < 4; i++) { jobs[i].id = i; jobs[i].out = sums; }
    run_all(summed, jobs, 4);
    ints(sums, 4); printf("\n");

    int seen[1] = {0};
    jobs[0].x = 5; jobs[0].out = seen;
    run_all(remember, jobs, 1);
    printf("%d %d\n", seen[0], 6);

    int cubes[5] = {0};
    for (int i = 0; i < 5; i++) { jobs[i].id = i; jobs[i].out = cubes; }
    run_all(cube, jobs, 5);
    ints(cubes, 5); printf(" false\n");

    int tens[4] = {0};
    for (int i = 0; i < 4; i++) { jobs[i].id = i; jobs[i].out = tens; }
    run_all(tenfold, jobs, 4);
    ints(tens, 4); printf("\n");

    pthread_t threads[4];
    int ids[4];
    for (int i = 0; i < 4; i++) {
        ids[i] = i;
        pthread_create(&threads[i], NULL, c_square, &ids[i]);
    }
    int total = 0;
    for (int i = 0; i < 4; i++) {
        void *back;
        pthread_join(threads[i], &back);
        total += *(int *)back;
    }
    printf("%d %d %d %d %d\n", c_squares[0], c_squares[1], c_squares[2], c_squares[3], total);
    pthread_t t;
    int seven = 7;
    void *result;
    pthread_create(&t, NULL, triple, &seven);
    pthread_join(t, &result);
    printf("%d\n", *(int *)result);
    return 0;
}
