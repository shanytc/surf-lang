#include <stdio.h>
#include <stdlib.h>

int volume(const int w, const int h, int d) {
    d = d + 1;
    return w * h * d;
}

int main(void) {
    const int a = 1, b = 2, c = 3, d = 4, e = 5, f = 6, g = 7, h = 8, i = 9, j = 10, k = 11;
    printf("%d %d %d %d %d %d %d %d %d %d %d\n", a, b, c, d, e, f, g, h, i, j, k);

    int m = 1, n = 2, o = 3;
    m += n + o;
    int p = 4, q = 5;
    double r = 0.5;
    const char *s = "vb";
    p += q;
    printf("%d %d %s\n", m, p + q, s);
    printf("%.1f\n", r);

    const int limit = m * 3;
    for (int x = 0; x < limit; x += 5) {
        printf("%d\n", x);
    }
    int *const ptr = malloc(2 * sizeof(int));
    ptr[0] = 42;
    ptr[1] = ptr[0] + 1;
    printf("%d %d\n", ptr[0], ptr[1]);
    printf("%d\n", volume(2, 3, 4));
    return 0;
}
