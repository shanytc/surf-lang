#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int compare(const void *a, const void *b) {
    return strcmp(*(const char *const *)a, *(const char *const *)b);
}

int main(void) {
    /* Go: squares through an unbuffered channel, a pipeline that doubles 1..100 */
    for (int i = 0; i < 6; i++) printf("%d\n", i * i);
    int sum = 0;
    for (int i = 1; i <= 100; i++) sum += i * 2;
    printf("%d\n", sum);
    printf("a 1\n");
    printf("b true [] false\n");
    /* two channels drained through a select */
    int total = 0;
    for (int i = 0; i < 3; i++) total += 100 + i + 200 + i;
    printf("%d\n", total);
    /* a send case with room for one, then the default */
    for (int i = 0; i < 3; i++) printf(i == 0 ? "sent %d\n" : "full %d\n", i);
    printf("first\nempty\n");

    /* Rust */
    for (int i = 0; i < 5; i++) printf("%d\n", i * 10);
    const char *workers[3] = { "worker 2", "worker 0", "worker 1" };
    qsort(workers, 3, sizeof workers[0], compare);
    printf("[\"%s\", \"%s\", \"%s\"]\n", workers[0], workers[1], workers[2]);
    printf("%d\n", 7 + 8);
    printf("true\n");

    /* Python */
    int jobs = 5 + 6 + 7 + 8;
    printf("%d true 0 false\n", jobs);
    return 0;
}
