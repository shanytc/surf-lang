#include <stdio.h>
#include <math.h>
static void add_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] + b[i]; }
static void sub_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] - b[i]; }
static void rsub_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = k - a[i]; }
static void mul_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] * b[i]; }
static void axpy_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] * k + b[i]; }
static void div_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] / 3.0; }
static void neg_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = -a[i]; }
static void fill_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = k; }
static void copy_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i]; }
static void zero_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = 0; }
static void mixed_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = (a[i] - b[i]) * (a[i] + b[i]) - k * 0.5; }
static void root_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = (float)sqrt(a[i] * a[i]); }
static void abs_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = fabs(a[i]); }
static void onto_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = c[i] + a[i] * k; }
static void pickgt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? a[i] : b[i]; }
static void kcipgt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? b[i] : a[i]; }
static void or0gt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] > k ? a[i] : 0.0; }
static int countgt_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] > k) n++; return n; }
static float mostgt_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (a[i] > m) m = a[i]; return m; }
static float tsomgt_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (m > a[i]) m = a[i]; return m; }
static void picklt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? a[i] : b[i]; }
static void kciplt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? b[i] : a[i]; }
static void or0lt_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] < k ? a[i] : 0.0; }
static int countlt_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] < k) n++; return n; }
static float mostlt_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (a[i] < m) m = a[i]; return m; }
static float tsomlt_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (m < a[i]) m = a[i]; return m; }
static void pickge_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? a[i] : b[i]; }
static void kcipge_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? b[i] : a[i]; }
static void or0ge_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] >= k ? a[i] : 0.0; }
static int countge_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] >= k) n++; return n; }
static float mostge_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (a[i] >= m) m = a[i]; return m; }
static float tsomge_f32(float *c, float *a, float *b, int from, int to, float k) { float m = k; for (int i = from; i < to; i++) if (m >= a[i]) m = a[i]; return m; }
static void pickle_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? a[i] : b[i]; }
static void kciple_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? b[i] : a[i]; }
static void or0le_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] <= k ? a[i] : 0.0; }
static int countle_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] <= k) n++; return n; }
static void pickeq_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? a[i] : b[i]; }
static void kcipeq_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? b[i] : a[i]; }
static void or0eq_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] == k ? a[i] : 0.0; }
static int counteq_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] == k) n++; return n; }
static void pickne_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? a[i] : b[i]; }
static void kcipne_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? b[i] : a[i]; }
static void or0ne_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = a[i] != k ? a[i] : 0.0; }
static int countne_f32(float *c, float *a, float *b, int from, int to, float k) { int n = 0; for (int i = from; i < to; i++) if (a[i] != k) n++; return n; }
static void clamp_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) { float x = a[i] * 3.0; if (x < -k) x = -k; if (x > k) x = k; c[i] = x; } }
static void two_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) { float x = a[i]; if ((x > b[i] && x < 5.0) || x == k) x = x * 2.0; else x = b[i]; c[i] = x; } }
static float both_f32(float *c, float *a, float *b, int from, int to, float k) { float m = a[0], l = a[0]; int n = 0; for (int i = from; i < to; i++) { if (a[i] > m) m = a[i]; if (a[i] < l) l = a[i]; if (a[i] > 0.0) n++; } return m * 3.0 - l + n; }
static void ahead_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i] = c[i + 1] * k; }
static void behind_f32(float *c, float *a, float *b, int from, int to, float k) { for (int i = from; i < to; i++) c[i + 1] = c[i] * 0.5 + a[i]; }
static void show_f32(float x) { if (x != x) printf(" none"); else printf(" %.9g", x); }
static double sum_f32(float *c) { double s = 0; int odd = 0; for (int i = 0; i < 80; i++) { float x = c[i]; if (x != x || x > 1e20 || x < -1e20) odd += i; else s = s * 0.75 + x; } return s + odd; }
static void over_f32(float *p, float *q, int n, float k) { for (int i = 0; i < n; i++) p[i] = q[i] * k; }
static void add_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] + b[i]; }
static void sub_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] - b[i]; }
static void rsub_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = k - a[i]; }
static void mul_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] * b[i]; }
static void axpy_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] * k + b[i]; }
static void div_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] / 3.0; }
static void neg_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = -a[i]; }
static void fill_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = k; }
static void copy_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i]; }
static void zero_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = 0; }
static void mixed_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = (a[i] - b[i]) * (a[i] + b[i]) - k * 0.5; }
static void root_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = sqrt(a[i] * a[i]); }
static void abs_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = fabs(a[i]); }
static void onto_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = c[i] + a[i] * k; }
static void pickgt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? a[i] : b[i]; }
static void kcipgt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? b[i] : a[i]; }
static void or0gt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] > k ? a[i] : 0.0; }
static int countgt_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] > k) n++; return n; }
static double mostgt_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (a[i] > m) m = a[i]; return m; }
static double tsomgt_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (m > a[i]) m = a[i]; return m; }
static void picklt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? a[i] : b[i]; }
static void kciplt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? b[i] : a[i]; }
static void or0lt_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] < k ? a[i] : 0.0; }
static int countlt_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] < k) n++; return n; }
static double mostlt_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (a[i] < m) m = a[i]; return m; }
static double tsomlt_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (m < a[i]) m = a[i]; return m; }
static void pickge_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? a[i] : b[i]; }
static void kcipge_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? b[i] : a[i]; }
static void or0ge_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] >= k ? a[i] : 0.0; }
static int countge_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] >= k) n++; return n; }
static double mostge_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (a[i] >= m) m = a[i]; return m; }
static double tsomge_f64(double *c, double *a, double *b, int from, int to, double k) { double m = k; for (int i = from; i < to; i++) if (m >= a[i]) m = a[i]; return m; }
static void pickle_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? a[i] : b[i]; }
static void kciple_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? b[i] : a[i]; }
static void or0le_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] <= k ? a[i] : 0.0; }
static int countle_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] <= k) n++; return n; }
static void pickeq_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? a[i] : b[i]; }
static void kcipeq_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? b[i] : a[i]; }
static void or0eq_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] == k ? a[i] : 0.0; }
static int counteq_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] == k) n++; return n; }
static void pickne_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? a[i] : b[i]; }
static void kcipne_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? b[i] : a[i]; }
static void or0ne_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = a[i] != k ? a[i] : 0.0; }
static int countne_f64(double *c, double *a, double *b, int from, int to, double k) { int n = 0; for (int i = from; i < to; i++) if (a[i] != k) n++; return n; }
static void clamp_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) { double x = a[i] * 3.0; if (x < -k) x = -k; if (x > k) x = k; c[i] = x; } }
static void two_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) { double x = a[i]; if ((x > b[i] && x < 5.0) || x == k) x = x * 2.0; else x = b[i]; c[i] = x; } }
static double both_f64(double *c, double *a, double *b, int from, int to, double k) { double m = a[0], l = a[0]; int n = 0; for (int i = from; i < to; i++) { if (a[i] > m) m = a[i]; if (a[i] < l) l = a[i]; if (a[i] > 0.0) n++; } return m * 3.0 - l + n; }
static void ahead_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i] = c[i + 1] * k; }
static void behind_f64(double *c, double *a, double *b, int from, int to, double k) { for (int i = from; i < to; i++) c[i + 1] = c[i] * 0.5 + a[i]; }
static void show_f64(double x) { if (x != x) printf(" none"); else printf(" %.17g", x); }
static double sum_f64(double *c) { double s = 0; int odd = 0; for (int i = 0; i < 80; i++) { double x = c[i]; if (x != x || x > 1e20 || x < -1e20) odd += i; else s = s * 0.75 + x; } return s + odd; }
static void over_f64(double *p, double *q, int n, double k) { for (int i = 0; i < n; i++) p[i] = q[i] * k; }
int main(void) {
    static float a_f32[80], b_f32[80], c_f32[80], plain_f32[80];
    float huge_f32 = 1e30, inf_f32 = huge_f32 * huge_f32, none_f32 = inf_f32 - inf_f32, nought_f32 = -0.0;
    for (int i = 0; i < 80; i++) {
        float x = ((i * 37) % 23 - 11) * 0.37;
        float y = ((i * 29) % 19 - 9) * 0.61;
        plain_f32[i] = x;
        a_f32[i] = i % 13 == 5 ? none_f32 : i % 17 == 3 ? inf_f32 : i % 17 == 9 ? -inf_f32 : i % 7 == 2 ? nought_f32 : i % 7 == 4 ? 0.0 : x;
        b_f32[i] = i % 11 == 6 ? none_f32 : i % 7 == 2 ? 0.0 : i % 7 == 4 ? nought_f32 : i % 5 == 1 ? a_f32[i] : y;
        c_f32[i] = 1.0;
    }
    static double a_f64[80], b_f64[80], c_f64[80], plain_f64[80];
    double huge_f64 = 1e300, inf_f64 = huge_f64 * huge_f64, none_f64 = inf_f64 - inf_f64, nought_f64 = -0.0;
    for (int i = 0; i < 80; i++) {
        double x = ((i * 37) % 23 - 11) * 0.37;
        double y = ((i * 29) % 19 - 9) * 0.61;
        plain_f64[i] = x;
        a_f64[i] = i % 13 == 5 ? none_f64 : i % 17 == 3 ? inf_f64 : i % 17 == 9 ? -inf_f64 : i % 7 == 2 ? nought_f64 : i % 7 == 4 ? 0.0 : x;
        b_f64[i] = i % 11 == 6 ? none_f64 : i % 7 == 2 ? 0.0 : i % 7 == 4 ? nought_f64 : i % 5 == 1 ? a_f64[i] : y;
        c_f64[i] = 1.0;
    }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; add_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("add f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; sub_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("sub f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; rsub_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("rsub f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; mul_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("mul f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; axpy_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("axpy f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; div_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("div f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; neg_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("neg f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; fill_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("fill f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; copy_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("copy f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; zero_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("zero f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; mixed_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("mixed f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; root_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("root f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; abs_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("abs f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; onto_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("onto f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; pickgt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("pickgt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kcipgt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kcipgt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0gt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0gt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countgt_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + countgt_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("countgt f32 %d\n", h); }
    printf("mostgt f32"); for (int k = 0; k < 42; k++) { show_f32(mostgt_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(mostgt_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(mostgt_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    printf("tsomgt f32"); for (int k = 0; k < 42; k++) { show_f32(tsomgt_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(tsomgt_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(tsomgt_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; picklt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("picklt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kciplt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kciplt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0lt_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0lt f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countlt_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + countlt_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("countlt f32 %d\n", h); }
    printf("mostlt f32"); for (int k = 0; k < 42; k++) { show_f32(mostlt_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(mostlt_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(mostlt_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    printf("tsomlt f32"); for (int k = 0; k < 42; k++) { show_f32(tsomlt_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(tsomlt_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(tsomlt_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; pickge_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("pickge f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kcipge_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kcipge f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0ge_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0ge f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countge_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + countge_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("countge f32 %d\n", h); }
    printf("mostge f32"); for (int k = 0; k < 42; k++) { show_f32(mostge_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(mostge_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(mostge_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    printf("tsomge f32"); for (int k = 0; k < 42; k++) { show_f32(tsomge_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(tsomge_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(tsomge_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; pickle_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("pickle f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kciple_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kciple f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0le_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0le f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countle_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + countle_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("countle f32 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; pickeq_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("pickeq f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kcipeq_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kcipeq f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0eq_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0eq f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + counteq_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + counteq_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("counteq f32 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; pickne_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("pickne f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; kcipne_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("kcipne f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; or0ne_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("or0ne f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countne_f32(c_f32, a_f32, b_f32, k % 5, k, 0.0) * 2 + countne_f32(c_f32, plain_f32, b_f32, k % 5, k, 0.37); printf("countne f32 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; clamp_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("clamp f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; two_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("two f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    printf("both f32"); for (int k = 0; k < 42; k++) { show_f32(both_f32(c_f32, a_f32, b_f32, k % 5, k, -0.0)); show_f32(both_f32(c_f32, plain_f32, b_f32, k % 5, k + 30, 0.1)); show_f32(both_f32(c_f32, a_f32, b_f32, k % 5, k, none_f32)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; ahead_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("ahead f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f32[i] = 1.5; behind_f32(c_f32, a_f32, b_f32, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f32(c_f32); } printf("behind f32 %.17g", h); for (int i = 0; i < 10; i++) show_f32(c_f32[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; add_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("add f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; sub_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("sub f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; rsub_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("rsub f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; mul_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("mul f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; axpy_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("axpy f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; div_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("div f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; neg_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("neg f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; fill_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("fill f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; copy_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("copy f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; zero_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("zero f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; mixed_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("mixed f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; root_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("root f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; abs_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("abs f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; onto_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("onto f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; pickgt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("pickgt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kcipgt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kcipgt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0gt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0gt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countgt_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + countgt_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("countgt f64 %d\n", h); }
    printf("mostgt f64"); for (int k = 0; k < 42; k++) { show_f64(mostgt_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(mostgt_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(mostgt_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    printf("tsomgt f64"); for (int k = 0; k < 42; k++) { show_f64(tsomgt_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(tsomgt_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(tsomgt_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; picklt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("picklt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kciplt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kciplt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0lt_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0lt f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countlt_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + countlt_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("countlt f64 %d\n", h); }
    printf("mostlt f64"); for (int k = 0; k < 42; k++) { show_f64(mostlt_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(mostlt_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(mostlt_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    printf("tsomlt f64"); for (int k = 0; k < 42; k++) { show_f64(tsomlt_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(tsomlt_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(tsomlt_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; pickge_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("pickge f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kcipge_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kcipge f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0ge_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0ge f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countge_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + countge_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("countge f64 %d\n", h); }
    printf("mostge f64"); for (int k = 0; k < 42; k++) { show_f64(mostge_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(mostge_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(mostge_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    printf("tsomge f64"); for (int k = 0; k < 42; k++) { show_f64(tsomge_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(tsomge_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(tsomge_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; pickle_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("pickle f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kciple_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kciple f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0le_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0le f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countle_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + countle_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("countle f64 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; pickeq_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("pickeq f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kcipeq_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kcipeq f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0eq_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0eq f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + counteq_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + counteq_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("counteq f64 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; pickne_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("pickne f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; kcipne_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("kcipne f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; or0ne_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("or0ne f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { int h = 0; for (int k = 0; k < 75; k++) h = h * 3 % 1000003 + countne_f64(c_f64, a_f64, b_f64, k % 5, k, 0.0) * 2 + countne_f64(c_f64, plain_f64, b_f64, k % 5, k, 0.37); printf("countne f64 %d\n", h); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; clamp_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("clamp f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; two_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("two f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    printf("both f64"); for (int k = 0; k < 42; k++) { show_f64(both_f64(c_f64, a_f64, b_f64, k % 5, k, -0.0)); show_f64(both_f64(c_f64, plain_f64, b_f64, k % 5, k + 30, 0.1)); show_f64(both_f64(c_f64, a_f64, b_f64, k % 5, k, none_f64)); } printf("\n");
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; ahead_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("ahead f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    { double h = 0.0; for (int k = 0; k < 42; k++) { for (int i = 0; i < 80; i++) c_f64[i] = 1.5; behind_f64(c_f64, a_f64, b_f64, k % 5, k + k % 3, 1.25); h = h * 0.875 + sum_f64(c_f64); } printf("behind f64 %.17g", h); for (int i = 0; i < 10; i++) show_f64(c_f64[i + 1]); printf("\n"); }
    static float room_f32[96];
    for (int apart = 0; apart < 13; apart++) {
        for (int i = 0; i < 96; i++) room_f32[i] = i * 0.5;
        over_f32(&room_f32[20 + apart], &room_f32[20], 40, 0.75);
        over_f32(&room_f32[40], &room_f32[40 + apart], 40, 1.25);
        double h = 0.0; for (int i = 0; i < 96; i++) h = h * 0.9375 + room_f32[i];
        printf("over f32 %d %.17g\n", apart, h);
    }
    static double room_f64[96];
    for (int apart = 0; apart < 13; apart++) {
        for (int i = 0; i < 96; i++) room_f64[i] = i * 0.5;
        over_f64(&room_f64[20 + apart], &room_f64[20], 40, 0.75);
        over_f64(&room_f64[40], &room_f64[40 + apart], 40, 1.25);
        double h = 0.0; for (int i = 0; i < 96; i++) h = h * 0.9375 + room_f64[i];
        printf("over f64 %d %.17g\n", apart, h);
    }
    return 0;
}
