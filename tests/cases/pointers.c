#include <stdio.h>
#include <stdlib.h>

void swap(int *a, int *b) {
    int t = *a;
    *a = *b;
    *b = t;
}

void set(int *p, int v) {
    *p = v;
}

void flip_first(int **pp) {
    (*pp)[0] = -(*pp)[0];
}

int main(void) {
    int x = 1, y = 2;
    swap(&x, &y);
    printf("%d %d\n", x, y);

    int *p = &x;
    *p = 50;
    printf("%d\n", x);
    set(&y, 60);
    printf("%d\n", y);
    printf("%d\n", *p + 1);

    int *arr = malloc(2 * sizeof(int));
    arr[0] = 42;
    arr[1] = 7;
    int **pp = &arr;
    flip_first(pp);
    printf("%d %d\n", arr[0], arr[1]);
    free(arr);
    return 0;
}
