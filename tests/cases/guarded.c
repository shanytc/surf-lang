/* The C twin of guarded.sf */
#include <stdio.h>
#include <stddef.h>
static int count_int(int *p, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) s += 1; return s; }
static long long sum_int(int *p, int *a, int n) { long long s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) s += a[i]; return s; }
static void store_int(int *c, int *p, int *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0) c[i] = a[i]; }
static void pick_int(int *c, int *p, int *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0 ? a[i] : p[i]; }
static void either_int(int *c, int *p, int *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0 || a[i] == 3 ? 1 : 0; }
static int most_int(int *p, int *a, int n) { int m = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] > m) m = a[i]; return m; }
static void given_int(int *c, int *p, int *a, int n) { for (int i = 0; i < n; i++) { int t = 0; if (p[i] != 0) t = a[i]; c[i] = t; } }
static int inner_int(int *p, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) if (a[i] > 2) s += 1; return s; }
static int find_int(int *p, int *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) return i; return -1; }
static int last_int(int *p, int *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) at = i; return at; }
static int every_int(int *p, int *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] != 3) all = 0; return all; }
static int three_int(int *p, int *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && (a[i] == 3 || a[i] == 2)) s += 1; return s; }
static void shown_int(int *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_int(void) {
    int p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        int *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_int(p, at, n));
            printf("%lld ", sum_int(p, at, n));
            store_int(c, p, at, n); shown_int(c);
            pick_int(c, p, at, n); shown_int(c);
            either_int(c, p, at, n); shown_int(c);
            printf("%d ", most_int(p, at, n));
            given_int(c, p, at, n); shown_int(c);
            printf("%d ", inner_int(p, at, n));
            printf("%d ", find_int(p, at, n));
            printf("%d ", last_int(p, at, n));
            printf("%d ", every_int(p, at, n));
            printf("%d ", three_int(p, at, n));
            printf("\n");
        }
    }
}
static int count_u8(unsigned char *p, unsigned char *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) s += 1; return s; }
static long long sum_u8(unsigned char *p, unsigned char *a, int n) { long long s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) s += a[i]; return s; }
static void store_u8(unsigned char *c, unsigned char *p, unsigned char *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0) c[i] = a[i]; }
static void pick_u8(unsigned char *c, unsigned char *p, unsigned char *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0 ? a[i] : p[i]; }
static void either_u8(unsigned char *c, unsigned char *p, unsigned char *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0 || a[i] == 3 ? 1 : 0; }
static unsigned char most_u8(unsigned char *p, unsigned char *a, int n) { unsigned char m = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] > m) m = a[i]; return m; }
static void given_u8(unsigned char *c, unsigned char *p, unsigned char *a, int n) { for (int i = 0; i < n; i++) { unsigned char t = 0; if (p[i] != 0) t = a[i]; c[i] = t; } }
static int inner_u8(unsigned char *p, unsigned char *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) if (a[i] > 2) s += 1; return s; }
static int find_u8(unsigned char *p, unsigned char *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) return i; return -1; }
static int last_u8(unsigned char *p, unsigned char *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) at = i; return at; }
static int every_u8(unsigned char *p, unsigned char *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] != 3) all = 0; return all; }
static int three_u8(unsigned char *p, unsigned char *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && (a[i] == 3 || a[i] == 2)) s += 1; return s; }
static void shown_u8(unsigned char *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_u8(void) {
    unsigned char p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        unsigned char *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_u8(p, at, n));
            printf("%lld ", sum_u8(p, at, n));
            store_u8(c, p, at, n); shown_u8(c);
            pick_u8(c, p, at, n); shown_u8(c);
            either_u8(c, p, at, n); shown_u8(c);
            printf("%d ", most_u8(p, at, n));
            given_u8(c, p, at, n); shown_u8(c);
            printf("%d ", inner_u8(p, at, n));
            printf("%d ", find_u8(p, at, n));
            printf("%d ", last_u8(p, at, n));
            printf("%d ", every_u8(p, at, n));
            printf("%d ", three_u8(p, at, n));
            printf("\n");
        }
    }
}
static int count_i16(short *p, short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) s += 1; return s; }
static long long sum_i16(short *p, short *a, int n) { long long s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) s += a[i]; return s; }
static void store_i16(short *c, short *p, short *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0) c[i] = a[i]; }
static void pick_i16(short *c, short *p, short *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0 ? a[i] : p[i]; }
static void either_i16(short *c, short *p, short *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0 || a[i] == 3 ? 1 : 0; }
static short most_i16(short *p, short *a, int n) { short m = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] > m) m = a[i]; return m; }
static void given_i16(short *c, short *p, short *a, int n) { for (int i = 0; i < n; i++) { short t = 0; if (p[i] != 0) t = a[i]; c[i] = t; } }
static int inner_i16(short *p, short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) if (a[i] > 2) s += 1; return s; }
static int find_i16(short *p, short *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) return i; return -1; }
static int last_i16(short *p, short *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) at = i; return at; }
static int every_i16(short *p, short *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] != 3) all = 0; return all; }
static int three_i16(short *p, short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && (a[i] == 3 || a[i] == 2)) s += 1; return s; }
static void shown_i16(short *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_i16(void) {
    short p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        short *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_i16(p, at, n));
            printf("%lld ", sum_i16(p, at, n));
            store_i16(c, p, at, n); shown_i16(c);
            pick_i16(c, p, at, n); shown_i16(c);
            either_i16(c, p, at, n); shown_i16(c);
            printf("%d ", most_i16(p, at, n));
            given_i16(c, p, at, n); shown_i16(c);
            printf("%d ", inner_i16(p, at, n));
            printf("%d ", find_i16(p, at, n));
            printf("%d ", last_i16(p, at, n));
            printf("%d ", every_i16(p, at, n));
            printf("%d ", three_i16(p, at, n));
            printf("\n");
        }
    }
}
static int count_u16(unsigned short *p, unsigned short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) s += 1; return s; }
static long long sum_u16(unsigned short *p, unsigned short *a, int n) { long long s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) s += a[i]; return s; }
static void store_u16(unsigned short *c, unsigned short *p, unsigned short *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0) c[i] = a[i]; }
static void pick_u16(unsigned short *c, unsigned short *p, unsigned short *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0 ? a[i] : p[i]; }
static void either_u16(unsigned short *c, unsigned short *p, unsigned short *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0 || a[i] == 3 ? 1 : 0; }
static unsigned short most_u16(unsigned short *p, unsigned short *a, int n) { unsigned short m = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] > m) m = a[i]; return m; }
static void given_u16(unsigned short *c, unsigned short *p, unsigned short *a, int n) { for (int i = 0; i < n; i++) { unsigned short t = 0; if (p[i] != 0) t = a[i]; c[i] = t; } }
static int inner_u16(unsigned short *p, unsigned short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) if (a[i] > 2) s += 1; return s; }
static int find_u16(unsigned short *p, unsigned short *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) return i; return -1; }
static int last_u16(unsigned short *p, unsigned short *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) at = i; return at; }
static int every_u16(unsigned short *p, unsigned short *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] != 3) all = 0; return all; }
static int three_u16(unsigned short *p, unsigned short *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && (a[i] == 3 || a[i] == 2)) s += 1; return s; }
static void shown_u16(unsigned short *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_u16(void) {
    unsigned short p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        unsigned short *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_u16(p, at, n));
            printf("%lld ", sum_u16(p, at, n));
            store_u16(c, p, at, n); shown_u16(c);
            pick_u16(c, p, at, n); shown_u16(c);
            either_u16(c, p, at, n); shown_u16(c);
            printf("%d ", most_u16(p, at, n));
            given_u16(c, p, at, n); shown_u16(c);
            printf("%d ", inner_u16(p, at, n));
            printf("%d ", find_u16(p, at, n));
            printf("%d ", last_u16(p, at, n));
            printf("%d ", every_u16(p, at, n));
            printf("%d ", three_u16(p, at, n));
            printf("\n");
        }
    }
}
static int count_i64(long long *p, long long *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) s += 1; return s; }
static long long sum_i64(long long *p, long long *a, int n) { long long s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) s += a[i]; return s; }
static void store_i64(long long *c, long long *p, long long *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0) c[i] = a[i]; }
static void pick_i64(long long *c, long long *p, long long *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0 ? a[i] : p[i]; }
static void either_i64(long long *c, long long *p, long long *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0 || a[i] == 3 ? 1 : 0; }
static long long most_i64(long long *p, long long *a, int n) { long long m = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] > m) m = a[i]; return m; }
static void given_i64(long long *c, long long *p, long long *a, int n) { for (int i = 0; i < n; i++) { long long t = 0; if (p[i] != 0) t = a[i]; c[i] = t; } }
static int inner_i64(long long *p, long long *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0) if (a[i] > 2) s += 1; return s; }
static int find_i64(long long *p, long long *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) return i; return -1; }
static int last_i64(long long *p, long long *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] == 3) at = i; return at; }
static int every_i64(long long *p, long long *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0 && a[i] != 3) all = 0; return all; }
static int three_i64(long long *p, long long *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0 && (a[i] == 3 || a[i] == 2)) s += 1; return s; }
static void shown_i64(long long *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_i64(void) {
    long long p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        long long *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_i64(p, at, n));
            printf("%lld ", sum_i64(p, at, n));
            store_i64(c, p, at, n); shown_i64(c);
            pick_i64(c, p, at, n); shown_i64(c);
            either_i64(c, p, at, n); shown_i64(c);
            printf("%lld ", most_i64(p, at, n));
            given_i64(c, p, at, n); shown_i64(c);
            printf("%d ", inner_i64(p, at, n));
            printf("%d ", find_i64(p, at, n));
            printf("%d ", last_i64(p, at, n));
            printf("%d ", every_i64(p, at, n));
            printf("%d ", three_i64(p, at, n));
            printf("\n");
        }
    }
}
static int count_f64(double *p, double *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) s += 1; return s; }
static double sum_f64(double *p, double *a, int n) { double s = 0.0; for (int i = 0; i < n; i++) if (p[i] != 0.0) s += a[i]; return s; }
static void store_f64(double *c, double *p, double *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0.0) c[i] = a[i]; }
static void pick_f64(double *c, double *p, double *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0.0 ? a[i] : p[i]; }
static void either_f64(double *c, double *p, double *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0.0 || a[i] == 3.0 ? 1 : 0; }
static double most_f64(double *p, double *a, int n) { double m = 0.0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] > m) m = a[i]; return m; }
static void given_f64(double *c, double *p, double *a, int n) { for (int i = 0; i < n; i++) { double t = 0.0; if (p[i] != 0.0) t = a[i]; c[i] = t; } }
static int inner_f64(double *p, double *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0) if (a[i] > 2.0) s += 1; return s; }
static int find_f64(double *p, double *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) return i; return -1; }
static int last_f64(double *p, double *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) at = i; return at; }
static int every_f64(double *p, double *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] != 3.0) all = 0; return all; }
static int three_f64(double *p, double *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && (a[i] == 3.0 || a[i] == 2.0)) s += 1; return s; }
static void shown_f64(double *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_f64(void) {
    double p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        double *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_f64(p, at, n));
            printf("%g ", sum_f64(p, at, n));
            store_f64(c, p, at, n); shown_f64(c);
            pick_f64(c, p, at, n); shown_f64(c);
            either_f64(c, p, at, n); shown_f64(c);
            printf("%g ", most_f64(p, at, n));
            given_f64(c, p, at, n); shown_f64(c);
            printf("%d ", inner_f64(p, at, n));
            printf("%d ", find_f64(p, at, n));
            printf("%d ", last_f64(p, at, n));
            printf("%d ", every_f64(p, at, n));
            printf("%d ", three_f64(p, at, n));
            printf("\n");
        }
    }
}
static int count_f32(float *p, float *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) s += 1; return s; }
static double sum_f32(float *p, float *a, int n) { double s = 0.0; for (int i = 0; i < n; i++) if (p[i] != 0.0) s += a[i]; return s; }
static void store_f32(float *c, float *p, float *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0.0) c[i] = a[i]; }
static void pick_f32(float *c, float *p, float *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] != 0.0 ? a[i] : p[i]; }
static void either_f32(float *c, float *p, float *a, int n) { for (int i = 0; i < n; i++) c[i] = p[i] == 0.0 || a[i] == 3.0 ? 1 : 0; }
static float most_f32(float *p, float *a, int n) { float m = 0.0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] > m) m = a[i]; return m; }
static void given_f32(float *c, float *p, float *a, int n) { for (int i = 0; i < n; i++) { float t = 0.0; if (p[i] != 0.0) t = a[i]; c[i] = t; } }
static int inner_f32(float *p, float *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0) if (a[i] > 2.0) s += 1; return s; }
static int find_f32(float *p, float *a, int n) { for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) return i; return -1; }
static int last_f32(float *p, float *a, int n) { int at = -1; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] == 3.0) at = i; return at; }
static int every_f32(float *p, float *a, int n) { int all = 1; for (int i = 0; i < n; i++) if (p[i] != 0.0 && a[i] != 3.0) all = 0; return all; }
static int three_f32(float *p, float *a, int n) { int s = 0; for (int i = 0; i < n; i++) if (p[i] != 0.0 && (a[i] == 3.0 || a[i] == 2.0)) s += 1; return s; }
static void shown_f32(float *c) { double s = 0.0; for (int i = 0; i < 200; i++) { s = s * 0.5 + c[i]; c[i] = 1; } printf("%.17g ", s); }
static void all_f32(void) {
    float p[200], a[200], c[200];
    for (int i = 0; i < 200; i++) { p[i] = 0; a[i] = i % 5 + (i == 150 ? 90 : 0); c[i] = 1; }
    static const int ns[] = { 0, 1, 7, 33, 64, 130, 200 };
    for (int m = 0; m < 5; m++) {
        float *at = m == 0 ? NULL : a;
        for (int i = 0; i < 200; i++) p[i] = m > 0 && i % 5 < m ? 1 : 0;
        for (int j = 0; j < 7; j++) { int n = ns[j];
            printf("%d ", count_f32(p, at, n));
            printf("%g ", sum_f32(p, at, n));
            store_f32(c, p, at, n); shown_f32(c);
            pick_f32(c, p, at, n); shown_f32(c);
            either_f32(c, p, at, n); shown_f32(c);
            printf("%g ", most_f32(p, at, n));
            given_f32(c, p, at, n); shown_f32(c);
            printf("%d ", inner_f32(p, at, n));
            printf("%d ", find_f32(p, at, n));
            printf("%d ", last_f32(p, at, n));
            printf("%d ", every_f32(p, at, n));
            printf("%d ", three_f32(p, at, n));
            printf("\n");
        }
    }
}
int main(void) {
    printf("int\n"); all_int();
    printf("u8\n"); all_u8();
    printf("i16\n"); all_i16();
    printf("u16\n"); all_u16();
    printf("i64\n"); all_i64();
    printf("f64\n"); all_f64();
    printf("f32\n"); all_f32();
    return 0;
}
