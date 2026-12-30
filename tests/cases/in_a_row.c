#include <stdio.h>
#include <math.h>
static float dot_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[i] * b[i]; }
    return s + t * (float)m;
}
static float less_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s -= a[i] * b[i] + a[i]; }
    return s + t * (float)m;
}
static float turned_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s = a[i] * b[i] * a[i] + s; }
    return s + t * (float)m;
}
static float apart_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { float d = a[i] - b[i]; s += d < 0 ? -d : d; }
    return s + t * (float)m;
}
static float signs_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { float d = a[i] - b[i]; s += d < 0 ? d : -d; }
    return s + t * (float)m;
}
static float above_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { float d = a[i] * b[i]; if (d > 1) s += d; }
    return s + t * (float)m;
}
static float over_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += (a[i] - b[i]) * (a[i] - b[i]) / 3.0; }
    return s + t * (float)m;
}
static float two_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[i] * b[i] * b[i]; t += (a[i] + b[i]) * a[i]; }
    return s + t * t;
}
static float most_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { float d = a[i] * b[i] - a[i]; s += d; if (d > t) t = d; }
    return s + t * t;
}
static float many_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { float d = a[i] * b[i] - a[i]; s += d; if (d > 2) m += 1; }
    return s + t * (float)m;
}
static float back_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[n - 1 - i] * b[i] - b[i]; }
    return s + t * (float)m;
}
static float kept_f32(float *a, float *b, float *c, int n, float from) {
    float s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { c[i] = a[i] * b[i] - b[i]; s += a[i] * b[i] - b[i]; }
    return s + t * (float)m + c[0];
}
static double dot_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[i] * b[i]; }
    return s + t * (double)m;
}
static double less_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s -= a[i] * b[i] + a[i]; }
    return s + t * (double)m;
}
static double turned_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s = a[i] * b[i] * a[i] + s; }
    return s + t * (double)m;
}
static double apart_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { double d = a[i] - b[i]; s += d < 0 ? -d : d; }
    return s + t * (double)m;
}
static double signs_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { double d = a[i] - b[i]; s += d < 0 ? d : -d; }
    return s + t * (double)m;
}
static double above_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { double d = a[i] * b[i]; if (d > 1) s += d; }
    return s + t * (double)m;
}
static double over_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += (a[i] - b[i]) * (a[i] - b[i]) / 3.0; }
    return s + t * (double)m;
}
static double two_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[i] * b[i] * b[i]; t += (a[i] + b[i]) * a[i]; }
    return s + t * t;
}
static double most_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { double d = a[i] * b[i] - a[i]; s += d; if (d > t) t = d; }
    return s + t * t;
}
static double many_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { double d = a[i] * b[i] - a[i]; s += d; if (d > 2) m += 1; }
    return s + t * (double)m;
}
static double back_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { s += a[n - 1 - i] * b[i] - b[i]; }
    return s + t * (double)m;
}
static double kept_f64(double *a, double *b, double *c, int n, double from) {
    double s = from, t = 0.5; int m = 0; (void)m; (void)t;
    for (int i = 0; i < n; i++) { c[i] = a[i] * b[i] - b[i]; s += a[i] * b[i] - b[i]; }
    return s + t * (double)m + c[0];
}

static double key(double x) { return x != x ? 12345.0 : x; }

int main(void) {
    static float a_f32[70], b_f32[70], c_f32[70];
    double size_f32 = 1;
    for (int i = 0; i < 70; i++) {
        a_f32[i] = (float)((double)(i * 7919 % 1000) * 0.0731 * size_f32 - 20.0);
        b_f32[i] = (float)((double)(i * 31 % 17) * 0.37 / size_f32 - 1.5);
        size_f32 = i % 5 == 4 ? 1.0 : size_f32 * 37.0;
    }
    static double a_f64[70], b_f64[70], c_f64[70];
    double size_f64 = 1;
    for (int i = 0; i < 70; i++) {
        a_f64[i] = (double)((double)(i * 7919 % 1000) * 0.0731 * size_f64 - 20.0);
        b_f64[i] = (double)((double)(i * 31 % 17) * 0.37 / size_f64 - 1.5);
        size_f64 = i % 5 == 4 ? 1.0 : size_f64 * 37.0;
    }
    for (int n = 0; n <= 70; n++) printf("%d %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g\n", n, key(dot_f32(a_f32, b_f32, c_f32, n, 0)), key(less_f32(a_f32, b_f32, c_f32, n, 0)), key(turned_f32(a_f32, b_f32, c_f32, n, 0)), key(apart_f32(a_f32, b_f32, c_f32, n, 0)), key(signs_f32(a_f32, b_f32, c_f32, n, 0)), key(above_f32(a_f32, b_f32, c_f32, n, 0)), key(over_f32(a_f32, b_f32, c_f32, n, 0)), key(two_f32(a_f32, b_f32, c_f32, n, 0)), key(most_f32(a_f32, b_f32, c_f32, n, 0)), key(many_f32(a_f32, b_f32, c_f32, n, 0)), key(back_f32(a_f32, b_f32, c_f32, n, 0)), key(kept_f32(a_f32, b_f32, c_f32, n, 0)));
    for (int i = 0; i < 70; i++) a_f32[i] = -0.0;
    for (int n = 0; n < 20; n++) printf("%d %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g\n", n, key(dot_f32(a_f32, b_f32, c_f32, n, -0.0)), key(less_f32(a_f32, b_f32, c_f32, n, -0.0)), key(turned_f32(a_f32, b_f32, c_f32, n, -0.0)), key(apart_f32(a_f32, b_f32, c_f32, n, -0.0)), key(signs_f32(a_f32, b_f32, c_f32, n, -0.0)), key(above_f32(a_f32, b_f32, c_f32, n, -0.0)), key(over_f32(a_f32, b_f32, c_f32, n, -0.0)), key(two_f32(a_f32, b_f32, c_f32, n, -0.0)), key(most_f32(a_f32, b_f32, c_f32, n, -0.0)), key(many_f32(a_f32, b_f32, c_f32, n, -0.0)), key(back_f32(a_f32, b_f32, c_f32, n, -0.0)), key(kept_f32(a_f32, b_f32, c_f32, n, -0.0)));
    float big_f32 = 1e30; for (int i = 0; i < 12; i++) big_f32 = big_f32 * big_f32;
    a_f32[21] = big_f32; a_f32[43] = big_f32 - big_f32;
    for (int n = 16; n < 60; n++) printf("%d %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g %.9g\n", n, key(dot_f32(a_f32, b_f32, c_f32, n, 1)), key(less_f32(a_f32, b_f32, c_f32, n, 1)), key(turned_f32(a_f32, b_f32, c_f32, n, 1)), key(apart_f32(a_f32, b_f32, c_f32, n, 1)), key(signs_f32(a_f32, b_f32, c_f32, n, 1)), key(above_f32(a_f32, b_f32, c_f32, n, 1)), key(over_f32(a_f32, b_f32, c_f32, n, 1)), key(two_f32(a_f32, b_f32, c_f32, n, 1)), key(most_f32(a_f32, b_f32, c_f32, n, 1)), key(many_f32(a_f32, b_f32, c_f32, n, 1)), key(back_f32(a_f32, b_f32, c_f32, n, 1)), key(kept_f32(a_f32, b_f32, c_f32, n, 1)));
    for (int n = 0; n <= 70; n++) printf("%d %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g\n", n, key(dot_f64(a_f64, b_f64, c_f64, n, 0)), key(less_f64(a_f64, b_f64, c_f64, n, 0)), key(turned_f64(a_f64, b_f64, c_f64, n, 0)), key(apart_f64(a_f64, b_f64, c_f64, n, 0)), key(signs_f64(a_f64, b_f64, c_f64, n, 0)), key(above_f64(a_f64, b_f64, c_f64, n, 0)), key(over_f64(a_f64, b_f64, c_f64, n, 0)), key(two_f64(a_f64, b_f64, c_f64, n, 0)), key(most_f64(a_f64, b_f64, c_f64, n, 0)), key(many_f64(a_f64, b_f64, c_f64, n, 0)), key(back_f64(a_f64, b_f64, c_f64, n, 0)), key(kept_f64(a_f64, b_f64, c_f64, n, 0)));
    for (int i = 0; i < 70; i++) a_f64[i] = -0.0;
    for (int n = 0; n < 20; n++) printf("%d %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g\n", n, key(dot_f64(a_f64, b_f64, c_f64, n, -0.0)), key(less_f64(a_f64, b_f64, c_f64, n, -0.0)), key(turned_f64(a_f64, b_f64, c_f64, n, -0.0)), key(apart_f64(a_f64, b_f64, c_f64, n, -0.0)), key(signs_f64(a_f64, b_f64, c_f64, n, -0.0)), key(above_f64(a_f64, b_f64, c_f64, n, -0.0)), key(over_f64(a_f64, b_f64, c_f64, n, -0.0)), key(two_f64(a_f64, b_f64, c_f64, n, -0.0)), key(most_f64(a_f64, b_f64, c_f64, n, -0.0)), key(many_f64(a_f64, b_f64, c_f64, n, -0.0)), key(back_f64(a_f64, b_f64, c_f64, n, -0.0)), key(kept_f64(a_f64, b_f64, c_f64, n, -0.0)));
    double big_f64 = 1e30; for (int i = 0; i < 12; i++) big_f64 = big_f64 * big_f64;
    a_f64[21] = big_f64; a_f64[43] = big_f64 - big_f64;
    for (int n = 16; n < 60; n++) printf("%d %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g %.17g\n", n, key(dot_f64(a_f64, b_f64, c_f64, n, 1)), key(less_f64(a_f64, b_f64, c_f64, n, 1)), key(turned_f64(a_f64, b_f64, c_f64, n, 1)), key(apart_f64(a_f64, b_f64, c_f64, n, 1)), key(signs_f64(a_f64, b_f64, c_f64, n, 1)), key(above_f64(a_f64, b_f64, c_f64, n, 1)), key(over_f64(a_f64, b_f64, c_f64, n, 1)), key(two_f64(a_f64, b_f64, c_f64, n, 1)), key(most_f64(a_f64, b_f64, c_f64, n, 1)), key(many_f64(a_f64, b_f64, c_f64, n, 1)), key(back_f64(a_f64, b_f64, c_f64, n, 1)), key(kept_f64(a_f64, b_f64, c_f64, n, 1)));
    return 0;
}
