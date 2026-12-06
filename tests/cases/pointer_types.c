#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

void fill(int *p, int n) {
    for (int i = 0; i < n; i++) {
        p[i] = (i + 1) * 10;
    }
}

int *alloc_ints(int n) {
    return malloc(n * sizeof(int));
}

void swap(int *a, int *b) {
    int t = *a;
    *a = *b;
    *b = t;
}

int sum(int *from, int *to) {
    int total = 0;
    while (from < to) {
        total += *from;
        from = from + 1;
    }
    return total;
}

int *biggest_row(int **rows, int count) {
    int *best = rows[0];
    for (int r = 1; r < count; r++) {
        if (rows[r][0] > best[0]) {
            best = rows[r];
        }
    }
    return best;
}

int main(void) {
    int *a = alloc_ints(5);
    fill(a, 5);
    int *end = a + 5;
    printf("%d %d\n", sum(a, end), (int)(end - a));

    int *p = a;
    int *q = 2 + p;
    printf("%d %d %d %d\n", *q, q[1], (int)(q - p), (int)(p - q));
    swap(a, a + 4);
    printf("%d %d\n", a[0], a[4]);

    int x = 1, y = 2;
    int *px = &x, *py = &y;
    swap(px, py);
    printf("%d %d\n", x, y);

    int **rows = malloc(3 * sizeof(int *));
    for (int r = 0; r < 3; r++) {
        rows[r] = alloc_ints(2);
        rows[r][0] = r * 7 % 5;
        rows[r][1] = r * r;
    }
    int **second = rows + 1;
    printf("%d %d %d\n", (*second)[0], (*second)[1], rows[2][1]);
    printf("%d\n", biggest_row(rows, 3)[0]);
    int *any = rows[2];
    printf("%d\n", any[1]);

    int *none = 0;
    printf("%s\n", truth(none == 0));
    printf("%s\n", truth(sizeof(int *) == sizeof(int *)));
    printf("%s\n", truth(sizeof(int **) == sizeof(char *)));
    return 0;
}
