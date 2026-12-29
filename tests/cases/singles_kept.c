#include <stdio.h>
static void shown(int n, float x) { printf("%d %.9g\n", n, x); }

static float many(int n, float k) {
    float a = k, b = k * 2.0, c = k + 3.0, d = k - 4.0, e = k * 5.0, g = k + 6.0;
    float h = k * 0.7, i = k * 0.8, j = k - 0.9, l = k * 1.1, m = k + 1.2, o = k * 1.3;
    float p = k * 1.4, q = k * 1.5, r = k - 1.6, s = 0.0;
    for (int t = 0; t < n; t++) {
        a = a * b + c; b = b * 0.5 + d; c = c - e * 0.25; d = d * 0.75 + g; e = e + h * 0.125; g = g * 0.5 - i;
        if (t % 5 == 3) shown(t, a);
        h = h * 0.9 + j; i = i * 0.8 + l; j = j * 0.7 + m; l = l * 0.6 + o; m = m * 0.5 + p; o = o * 0.4 + q; p = p * 0.3 + r; q = q * 0.2 + s; r = r * 0.1 + a;
        s = t % 3 == 0 ? a : t % 3 == 1 ? b : -c;
    }
    return a + b + c + d + e + g + h + i + j + l + m + o + p + q + r + s;
}

int main(void) {
    volatile float big = 1e30f;
    float inf = big * big, none = inf - inf, nought = -0.0f;
    float a[30], b[30], c[30];
    for (int i = 0; i < 30; i++) {
        float x = ((i * 37) % 23 - 11) * 0.37;
        float y = ((i * 29) % 19 - 9) * 0.61;
        a[i] = i % 13 == 5 ? none : i % 17 == 3 ? inf : i % 17 == 9 ? -inf : i % 7 == 2 ? nought : i % 7 == 4 ? 0.0f : x;
        b[i] = i % 11 == 6 ? none : i % 7 == 2 ? 0.0f : i % 7 == 4 ? nought : i % 5 == 1 ? a[i] : y;
        c[i] = 1;
    }
    for (int i = 0; i < 30; i++) {
        if (a[i] == a[i] && b[i] == b[i]) printf("%d %.9g %.9g %.9g\n", i, a[i], b[i], c[i]); else printf("%d none\n", i);
    }
    printf("%.9g\n", many(12, 1.25f));
    printf("%.9g\n", many(7, -0.3f));
    return 0;
}
