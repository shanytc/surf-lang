/* The C twin of edges.sf */
#include <stdio.h>
static void blur(double *c, double *a, int n) { for (int i = 0; i < n; i++) { if (i > 0 && i < n - 1) { c[i] = (a[i - 1] + a[i] + a[i + 1]) / 3.0; } } }
static void border(int *c, int *a, int n) { for (int i = 0; i < n; i++) { if (i == 0 || i == n - 1) { c[i] = a[i]; } else { c[i] = a[i - 1] + a[i + 1]; } } }
static void skips(int *c, int *a, int n) { for (int i = 0; i < n; i++) { if (i < 2) { continue; } if (i >= n - 2) { continue; } c[i] = a[i - 2] - a[i + 2]; } }
static void sides(int *c, int *a, int n) {
    for (int i = 0; i < n; i++) {
        int s = a[i] * 2;
        if (i > 0) { s += a[i - 1]; }
        if (i + 1 < n) { s += a[i + 1]; }
        c[i] = s;
    }
}
static void chosen(int *c, int *a, int n) { for (int i = 0; i < n; i++) { c[i] = (i == 0 ? 7 : a[i - 1]) ^ (i == n - 1 ? 9 : a[i + 1]); } }
static void around(int *c, int *a, int n) { for (int i = 0; i < n; i++) { c[i] = a[(i + 1) % n] - a[(i - 1 + n) % n]; } }
static void around3(int *c, int *a, int n) { for (int i = 0; i < n; i++) { c[i] = a[(i + n - 3) % n] + a[(i + 3) % n] * 2 + a[(n + i - 1) % n]; } }
static void from_at(int *c, int *a, int from, int n) { for (int i = from; i < n; i++) { if (i >= 1 && i <= n - 2) { c[i] = a[i - 1] + a[i + 1]; } } }
static void upto(int *c, int *a, int n) { for (int i = 0; i <= n; i++) { if (i > 0 && i < n) { c[i] = a[i - 1] * a[i + 1]; } else { c[i] = -i; } } }
static void whiled(int *c, int *a, int n) { int i = 0; while (i < n) { if (i > 0) { c[i] = a[i] - a[i - 1]; } else { c[i] = 5; } i += 1; } }
static void radius(int *c, int *a, int n, int r) { for (int i = 0; i < n; i++) { if (i >= r && i < n - r) { c[i] = a[i - r] + a[i + r]; } else { c[i] = 0; } } }
static void one_place(int *c, int *a, int n, int k) { for (int i = 0; i < n; i++) { c[i] = i == k ? -1 : a[i] + 1; } }
static void half(int *c, int *a, int n, int k) { for (int i = 0; i < n; i++) { if (i < k) { c[i] = a[i]; } else { c[i] = a[i] * 3; } } }
static int differences(int *a, int n) { int s = 0; for (int i = 0; i < n; i++) { if (i > 0) { s += a[i] > a[i - 1] ? a[i] - a[i - 1] : a[i - 1] - a[i]; } } return s; }
static void known(int *c, int *a) { for (int i = 0; i < 100; i++) { if (i > 0 && i < 99) { c[i] = a[i - 1] + a[i + 1]; } else { c[i] = 1; } } }
static void known_few(int *c, int *a) { for (int i = 0; i < 9; i++) { if (i > 0 && i < 8) { c[i] = a[i - 1] + a[i + 1]; } else { c[i] = 1; } } }
static void grid(int *c, int *a, int w, int h) {
    for (int y = 0; y < h; y++) {
        for (int x = 0; x < w; x++) {
            if (y > 0 && y < h - 1 && x > 0 && x < w - 1) {
                c[y * w + x] = a[y * w + x - 1] + a[y * w + x + 1] + a[(y - 1) * w + x] + a[(y + 1) * w + x] - 4 * a[y * w + x];
            }
        }
    }
}
static void life(int *c, int *a, int w, int h) {
    for (int y = 0; y < h; y++) {
        for (int x = 0; x < w; x++) {
            int up = (y - 1 + h) % h;
            int down = (y + 1) % h;
            int left = (x - 1 + w) % w;
            int right = (x + 1) % w;
            int near = a[up * w + left] + a[up * w + x] + a[up * w + right] + a[y * w + left] + a[y * w + right] + a[down * w + left] + a[down * w + x] + a[down * w + right];
            c[y * w + x] = near == 3 || (near == 2 && a[y * w + x] == 1) ? 1 : 0;
        }
    }
}
static void moved(int *c, int *a, int n) { int k = 3; for (int i = 0; i < n; i++) { if (i > k) { c[i] = a[i]; k += 2; } else { c[i] = k; } } }
static int left_early(int *a, int n, int x) { for (int i = 0; i < n; i++) { if (i > 0 && a[i] == x) { return i; } } return -1; }
static void in_list(int *c, int *a, int count) { for (int i = 0; i < count; i++) { if (i > 0 && i < count - 1) { c[i] = a[i - 1] + a[i + 1]; } else { c[i] = a[i]; } } }
static int after(int *c, int *a, int n) { int i = 0; for (i = 0; i < n; i++) { if (i != 0) { c[i] = a[i - 1]; } } return i; }

static void shown(int *c, int n) { int s = 0; for (int i = 0; i < n; i++) { s = s * 31 + c[i]; c[i] = 0; } printf("%d ", s); }

int main(void) {
    int a[320];
    int b[320];
    int c[320];
    double d[320];
    double e[320];
    for (int i = 0; i < 320; i++) { a[i] = (i * 7919) % 1009 - 300; b[i] = (i * i + i / 3) % 3 == 1 ? 1 : 0; c[i] = 0; d[i] = i * 0.75 - (i % 7); e[i] = 0.0; }
    for (int n = 0; n < 60; n++) {
        int m = n < 45 ? n : n * 5;
        blur(&e[0], &d[0], m);
        double s = 0.0;
        for (int i = 0; i < 320; i++) { s = s * 0.5 + e[i]; e[i] = 0.0; }
        printf("%.17g ", s);
        border(&c[0], &a[0], m); shown(&c[0], 320);
        skips(&c[0], &a[0], m); shown(&c[0], 320);
        sides(&c[0], &a[0], m); shown(&c[0], 320);
        chosen(&c[0], &a[1], m); shown(&c[0], 320);
        around(&c[0], &a[0], m); shown(&c[0], 320);
        if (m >= 3) { around3(&c[0], &a[0], m); shown(&c[0], 320); }
        from_at(&c[20], &a[20], n % 23 - 9, m); shown(&c[0], 320);
        upto(&c[0], &a[0], m); shown(&c[0], 320);
        whiled(&c[0], &a[0], m); shown(&c[0], 320);
        radius(&c[0], &a[0], m, n % 9); shown(&c[0], 320);
        one_place(&c[0], &a[0], m, n % 31 - 2); shown(&c[0], 320);
        half(&c[0], &a[0], m, n * 2 - 5); shown(&c[0], 320);
        printf("%d ", differences(&a[0], m));
        moved(&c[0], &a[0], m); shown(&c[0], 320);
        printf("%d ", left_early(&a[0], m, a[n]));
        printf("%d\n", after(&c[0], &a[0], m)); shown(&c[0], 320);
        int w = n % 17 + 1;
        int h = n % 11 + 1;
        grid(&c[0], &a[0], w, h); shown(&c[0], 320);
        life(&c[0], &b[0], w, h); shown(&c[0], 320);
        int xs[320];
        int ys[320];
        for (int i = 0; i < m; i++) { xs[i] = a[i]; ys[i] = 0; }
        in_list(ys, xs, m);
        int t = 0;
        for (int j = 0; j < m; j++) { int y = ys[j]; t = t * 31 + y; }
        printf("%d\n", t);
    }
    known(&c[0], &a[0]); shown(&c[0], 320);
    known_few(&c[0], &a[0]); shown(&c[0], 320);
    grid(&c[0], &a[0], 40, 8); shown(&c[0], 320);
    life(&c[0], &b[0], 40, 8);
    shown(&c[0], 320);
    printf("\n");
}
