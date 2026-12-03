#include <stdio.h>

int area(int w, int h) {
    return w * h;
}

int perimeter(int w, int h) {
    return 2 * (w + h);
}

int scale(int k, int n, int m) {
    return k * n + m;
}

const char *plural(int n) {
    return n == 1 ? "box" : "boxes";
}

void show(const char *label, int value) {
    printf("%s: %d\n", label, value);
}

int twice(int x) {
    return x * 2;
}

int main(void) {
    int a = 3, b = 4, c = 5, d = 6, e = 7, e2 = 70, f = 8, f2 = 80, g = 9, h = -1, i = 10;
    printf("%d %d %d %d %d\n", a, b, c, d, i);
    printf("%d %d %d %d %d %d\n", e, e2, f, f2, g, h);

    show("area", area(a, b));
    show("perimeter", perimeter(c, d));
    show("scale", scale(e, f, g));
    show("twice", twice(21));
    printf("%d %s\n", 1, plural(1));
    printf("%d %s\n", 2, plural(2));
    const char *s = plural(3);
    const char *t = "text";
    const char *u = s;
    printf("%s %s %s\n", s, t, u);

    int total = 0;
    for (int k = 0; k < 3; k++) {
        total += k;
    }
    for (int k = 10; k > 7; k--) {
        total += k;
    }
    for (int k = 0; k < 4; k += 1) {
        total += k * 100;
    }
    printf("%d\n", total);

    int *x = &d;
    *x = 60;
    printf("%d\n", d);

    int y = 3;
    int *py = &y;
    *py += 1;
    printf("%d\n", y);

    double half = 0.5, two = 2, zero = 0;
    printf("%.1f\n", half);
    printf("%.1f\n", two);
    printf("%.1f\n", zero);
    return 0;
}
