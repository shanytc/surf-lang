#include <stdio.h>
#include <math.h>
struct P { float x, y; double w; };
static float mix(float a, float b) { return a * b + a / b - b; }
static double wide(float a, double b) { return a * b + a; }
static float half(float a) { return a * 0.5; }
static float pick(float a, float b) { return a < b ? a : b; }
static float rec(int n, float x) { if (n == 0) return x; return rec(n - 1, x * (float)1.1) + x; }
static float sums(float *a, int n) {
    float s = 0; double t = 0;
    for (int i = 0; i < n; i++) { s += a[i]; t += a[i]; }
    return s - (float)t;
}
static float many(float a, float b, float c, float d, float e, float f, float g) {
    float p = a * b, q = c * d, r = e * f, s = g * a, t = b * c, u = d * e, v = f * g, w = a * c;
    float p2 = p + q, q2 = q - r, r2 = r * s, s2 = s + t, t2 = t - u, u2 = u * v, v2 = v + w, w2 = w - p;
    printf("%.9g %.9g\n", half(p2), half(q2));
    return p * p2 + q * q2 + r * r2 + s * s2 + t * t2 + u * u2 + v * v2 + w * w2;
}
int main(void) {
    float a = 1.1, b = 3.3; double d = 2.2;
    printf("%.9g %.17g %.9g %.9g %.9g\n", mix(a, b), wide(a, d), half(a), pick(a, b), rec(10, a));
    printf("%.9g %.9g %.9g %.9g %.9g %.17g %.9g\n", a + b, a - b, a * b, a / b, -a, a * d, a + 1);
    float c = (float)((double)a * (double)b), e = (float)sqrt(a), g = (float)16777217;
    printf("%.9g %.9g %.9g %d %d\n", c, e, g, (int)(a * 100.0), (int)(g / 3.0));
    printf("%d %d %d %d %d %d\n", a < b, a > b, a == b, a != b, a == 1.1, d > a);
    float xs[100];
    for (int k = 0; k < 100; k++) xs[k] = (float)(k * k) * 0.37 - 7.0;
    printf("%.9g\n", sums(xs, 100));
    float m = xs[0]; int least = 0, neg = 0;
    for (int k = 0; k < 100; k++) { if (xs[k] > m) m = xs[k]; if (xs[k] < 1.0) least++; if (xs[k] * -1.0 > xs[3]) neg++; }
    printf("%.9g %d %d\n", m, least, neg);
    for (int k = 0; k < 100; k++) xs[k] = xs[k] < 0.0 ? -xs[k] : xs[k] * 1.5;
    printf("%.9g %.9g %.9g\n", xs[0], xs[50], xs[99]);
    struct P ps[20];
    for (int k = 0; k < 20; k++) { ps[k].x = (float)k / 7.0; ps[k].y = 1.0 - (float)k; ps[k].w = 0; }
    for (int r = 0; r < 10; r++) for (int k = 0; k < 20; k++) { ps[k].w += ps[k].x * ps[k].y; ps[k].x += ps[k].y * 0.01; ps[k].y = ps[k].x - (float)ps[k].w; }
    printf("%.9g %.9g %.17g\n", ps[3].x, ps[7].y, ps[19].w);
    printf("%.9g\n", many(1.1, 2.2, 3.3, 4.4, 5.5, 6.6, 7.7));
    volatile float big = 3e38, tiny = 1e-40;
    printf("%d %d %d %d\n", big * 10.0 > big, tiny / 3.0 > 0.0, tiny * tiny == 0.0, big + 1.0 == big);
    float y = 0;
    for (int k = 1; k < 1000000; k++) y += 1.0 / (float)k;
    printf("%.9g\n", y);
    float z = 1; int n = 0;
    while (z > 0.0) { z *= 0.5; n++; }
    printf("%d\n", n);
    float f4[8], t = 0;
    for (int k = 0; k < 8; k++) f4[k] = (float)k * 0.1;
    for (int k = 0; k < 8; k++) t += f4[k] * f4[7 - k];
    printf("%.9g\n", t);
}
