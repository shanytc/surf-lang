#include <stdio.h>
int main(void) {
    int xs[20], n = 20, i, j;
    for (i = 0; i < n; i++) xs[i] = (i * 4 + 3) % 17;
    for (i = 1; i < n; i++) for (j = i; j > 0 && xs[j - 1] > xs[j]; j--) { int t = xs[j]; xs[j] = xs[j - 1]; xs[j - 1] = t; }
    printf("%d %d %d\n", n, xs[0], xs[n - 1]);
    printf("%d %d %d\n", 4, 2, 1);
    printf("%d %d %d\n", 4, 8, 13);
    printf("%d %d %d %d %d %d\n", 2, 7, 5, 9, 11, 13);
    return 0;
}
