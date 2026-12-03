#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int **rows = malloc(3 * sizeof(int *)), i = 0;
    while (i < 3) {
        int *row = malloc(3 * sizeof(int));
        row[0] = i;
        row[1] = i * 10;
        row[2] = i * 100;
        rows[i] = row;
        i += 1;
    }
    i = 0;
    while (i < 3) {
        int *r = rows[i];
        printf("%d %d %d\n", r[0], r[1], r[2]);
        i += 1;
    }
    int **p = rows + 2;
    int *last = *p;
    printf("%d\n", last[1]);
    p = p - 1;
    int *middle = *p;
    printf("%d\n", middle[2]);
    return 0;
}
