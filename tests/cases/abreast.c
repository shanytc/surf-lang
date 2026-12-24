// See abreast.sf.
#include <stdio.h>
static int calls = 0;
static int steps(double cx, double cy, int most) {
    double x = 0, y = 0;
    for (int i = 0; i < most; i++) {
        double xx = x * x, yy = y * y;
        if (xx + yy > 4.0) return i;
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
    }
    return most;
}
static double root(double a) {
    double x = a;
    for (int i = 0; i < 40; i++) {
        double next = 0.5 * (x + a / x);
        if (next >= x) return x;
        x = next;
    }
    return -1.0;
}
static double two_ways(double a) {
    double x = a, s = 0;
    for (int i = 0; i < 25; i++) {
        if (x < 0.001) return s;
        s += x;
        if (s > 9.5) return 0.0 - x;
        x = x * 0.75 - 0.0001;
    }
    return 100.0 + s;
}
static int noted(int n) { calls += n; return calls; }
int main(void) {
    for (int w = 0; w < 11; w++) {
        unsigned total = 0, mix = 7;
        for (int col = 0; col < w; col++) {
            int n = steps(-2.0 + (double)col * 0.3, 0.4, 50);
            total += n;
            mix = mix * 31 + n;
        }
        printf("%d %d %d\n", w, (int)total, (int)mix);
    }
    for (int row = 0; row < 12; row++) {
        for (int col = 0; col < 40; col++) {
            int n = steps(-2.2 + (double)col * 0.08, -1.1 + (double)row * 0.2, 30);
            printf("%c", n == 30 ? 35 : 97 + n % 26);
        }
        printf("\n");
    }
    double sum = 0;
    for (int k = 1; k < 30; k++) sum += root((double)k);
    printf("%.12f\n", sum);
    for (int k = 0; k < 23; k++) printf("%.9f ", two_ways((double)k * 0.37));
    printf("\n");
    unsigned seen = 0;
    for (int k = 0; k < 60; k++) {
        int n = steps(-1.9 + (double)k * 0.05, 0.1, 80);
        if (n % 3 == 1) continue;
        seen = seen * 3 + n + noted(k);
        if (n > 70) break;
    }
    printf("%d %d\n", (int)seen, calls);
    unsigned odd = 0;
    for (int k = 0; k < 17; k++) {
        double huge = 1.0e308 * (double)(k % 5);
        double a = ((double)k - 8.0) * 0.5 + (huge * 10.0 - huge * 10.0 * (double)(k % 4)) * 1.0e-9;
        double x = a;
        int n = 0;
        for (int i = 0; i < 20; i++) {
            if (x * x > 1000000.0) break;
            x = x * 1.5 - 0.25;
            n += 1;
        }
        odd = odd * 7 + n;
        printf("%d ", n);
    }
    printf("%d\n", (int)odd);
    int deep = 3 + calls % 5;
    double all = 0;
    for (int k = 5; k < 32; k++) {
        double v = 1.0, t = 0;
        for (int i = 2; i < deep + 9; i++) { v = v * 0.5 + (double)k; t = t + 0.125; if (t > 1.0e9) v = 0; }
        all = all * 0.5 + v + t;
    }
    printf("%.12f\n", all);
    unsigned a = 0, b = 0, c = 0;
    for (int k = 0; k < 37; k++) {
        double start = 3.0 + (double)k * 1.7, x = start;
        int i = 0;
        while (i < 45) { if (x < 1.0) break; x = x * 0.83; i++; }
        a = a * 5 + i;
        x = start; i = 0;
        while (i < 45) { if (!(x >= 2.0)) break; x = x * 0.91; i++; }
        b = b * 5 + i;
        x = start; i = 0;
        while (i < 45) { if (x <= 0.5) break; x = x - 1.25; i++; }
        c = c * 5 + i;
    }
    printf("%d %d %d\n", (int)a, (int)b, (int)c);
    unsigned long long far = 0;
    for (long long at = 3000000000LL; at < 3000000026LL; at++) {
        double x = (double)(at - 3000000000LL) * 0.1;
        int n = 0;
        while (n < 33) { if (x > 50.0) break; x = x * 1.25 + 0.5; n++; }
        far = far * 3 + n + at;
    }
    printf("%lld\n", (long long)far);
    return 0;
}
