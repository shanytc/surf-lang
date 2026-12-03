#include <stdlib.h>

int work(int n) {
    int *p = malloc(4 * n);
    p[0] = n * 2;
    int v = p[0];
    free(p);
    return v;
}

int main(void) {
    int x = work(21);
    x += 1;
    return 0;
}
