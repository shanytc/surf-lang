#include <stdio.h>
#include <string.h>

/* What vectors.sf must print: the same, with C's vector extension (gcc and clang) where it has
 * what's needed, and one lane at a time where it doesn't. */
typedef int v4si __attribute__((vector_size(16)));
typedef unsigned int v4su __attribute__((vector_size(16)));
typedef int v8si __attribute__((vector_size(32)));
typedef int v16si __attribute__((vector_size(64)));
typedef float v4sf __attribute__((vector_size(16)));
typedef double v4df __attribute__((vector_size(32)));
typedef unsigned char v16u __attribute__((vector_size(16)));
typedef unsigned char v64u __attribute__((vector_size(64)));
typedef signed char v16s __attribute__((vector_size(16)));
typedef unsigned short v8u16 __attribute__((vector_size(16)));
typedef long long v2di __attribute__((vector_size(16)));

typedef struct {
    v4sf pos, vel;
} Particle;

static v4si offsets = {1, 10, 100, 1000};

#define SHOW(v, n, fmt) do { printf("["); for (int i_ = 0; i_ < (n); i_++) printf(i_ ? ", " fmt : fmt, (v)[i_]); printf("]"); } while (0)
#define SHOWI(v, n) SHOW(v, n, "%d")

static v4si hundredths(v4sf v) {
    return __builtin_convertvector(v * 100.0f, v4si);
}

static double dot(v4df a, v4df b) {
    v4df p = a * b;
    double s = p[0];
    for (int i = 1; i < 4; i++) s += p[i];
    return s;
}

static void step(Particle *p, float dt) {
    p->pos = p->pos + p->vel * dt;
}

static v8si clamp(v8si v, int low, int high) {
    v8si r;
    for (int i = 0; i < 8; i++) r[i] = v[i] < low ? low : v[i] > high ? high : v[i];
    return r;
}

static v4si select4(v4si m, v4si a, v4si b) {
    v4si r;
    for (int i = 0; i < 4; i++) r[i] = m[i] ? a[i] : b[i];
    return r;
}

static int any4(v4si m) { for (int i = 0; i < 4; i++) if (m[i]) return 1; return 0; }
static int all4(v4si m) { for (int i = 0; i < 4; i++) if (!m[i]) return 0; return 1; }
static const char *b(int x) { return x ? "true" : "false"; }

int main(void) {
    v4si a = {1, -2, 3, 4};
    v4si bb = {10, 20, 30, 40};
    v4si c = {7, 7, 7, 7};
    v4si d = {5, 6, 7, 8};
    v4si e = {9, 9, 9, 9};
    SHOWI(a, 4); printf(" "); SHOWI(bb, 4); printf(" "); SHOWI(c, 4); printf(" "); SHOWI(d, 4); printf(" "); SHOWI(e, 4); printf(" "); SHOWI(offsets, 4); printf("\n");

    SHOWI(a + bb, 4); printf(" "); SHOWI(bb - a, 4); printf(" "); SHOWI(a * bb, 4); printf(" "); SHOWI(bb / a, 4); printf(" "); SHOWI(bb % 7, 4); printf(" ");
    SHOWI(100 - a, 4); printf(" "); SHOWI(-a, 4); printf(" "); SHOWI(a * 3 + d, 4); printf("\n");
    v4si big = {2147483647, -2147483647, 65536, 3};
    int bigsum = 0;
    for (int i = 0; i < 4; i++) bigsum += big[i];
    SHOWI(big + 1, 4); printf(" "); SHOWI(big * big, 4); printf(" "); SHOWI(-big - 1, 4); printf(" %d\n", bigsum);

    SHOWI(a & bb, 4); printf(" "); SHOWI(a | 5, 4); printf(" "); SHOWI(a ^ bb, 4); printf(" "); SHOWI(~a, 4); printf(" "); SHOWI(bb << 2, 4); printf(" ");
    SHOWI(a >> 1, 4); printf(" "); SHOWI((a << 30) >> 30, 4); printf("\n");

    v4si two = {2, 2, 2, 5};
    v4si m = a < two;
    SHOWI(m, 4); printf(" "); SHOWI(select4(m, a, bb), 4); printf(" %s %s %s %s ", b(any4(m)), b(all4(m)), b(all4(a == a)), b(any4(a != a)));
    SHOWI(select4(bb >= 20, bb, -bb), 4); printf("\n");

    int sum = 0, lo = a[0], hi = a[0];
    v4si mn, mx, ab;
    for (int i = 0; i < 4; i++) {
        sum += a[i];
        if (a[i] < lo) lo = a[i];
        if (a[i] > hi) hi = a[i];
        mn[i] = bb[i] < a[i] ? bb[i] : a[i];
        mx[i] = c[i] > a[i] ? c[i] : a[i];
        ab[i] = a[i] < 0 ? -a[i] : a[i];
    }
    printf("%d %d %d ", sum, lo, hi); SHOWI(mn, 4); printf(" "); SHOWI(mx, 4); printf(" "); SHOWI(ab, 4); printf("\n");

    v4si f = a;
    f[2] = 100;
    int picked[8] = {0, 0, 3, 3, 1, 2, 1, 2};
    printf("%d ", f[0] + f[2]); SHOWI(f, 4); printf(" 4 [%d, %d, %d, %d] [", a[3], a[2], a[1], a[0]);
    for (int i = 0; i < 8; i++) printf(i ? ", %d" : "%d", a[picked[i]]);
    printf("]\n");
    printf("[%d, %d, %d, %d] [%d, %d, %d, %d] [%d, %d, %d, %d]\n", a[1], a[2], a[3], a[0], a[3], a[0], a[1], a[2], a[1], a[2], a[3], a[0]);

    v4si g = a;
    g += bb;
    g *= 2;
    g -= 1;
    g = g >> 1;
    SHOWI(g, 4); printf("\n");

    v16u u = (v16u){0} + 250;
    u = u + 10;
    v16s s = (v16s){0} + 100;
    s = s + 100;
    v16s s2 = s >> 1;
    v8u16 w = (v8u16){65535, 1, 2, 3, 4, 5, 6, 7} * 3;
    v2di q = (v2di){9000000000000LL, -5} * 1000;
    unsigned char usum = 0;
    signed char smin = s[0];
    for (int i = 0; i < 16; i++) {
        usum += u[i];
        if (s[i] < smin) smin = s[i];
    }
    SHOW(u, 16, "%d"); printf(" "); SHOW(s, 16, "%d"); printf(" "); SHOW(s2, 16, "%d"); printf(" "); SHOW(w, 8, "%d"); printf(" "); SHOW(q, 2, "%lld");
    printf(" %d %d\n", usum, smin);

    v4sf x = {1.5f, -2.25f, 3.0f, 0.1f};
    v4sf y = {2.0f, 2.0f, 2.0f, 2.0f};
    v4sf xa, xm;
    for (int i = 0; i < 4; i++) {
        xa[i] = x[i] < 0 ? -x[i] : x[i];
        xm[i] = y[i] > x[i] ? y[i] : x[i];
    }
    SHOWI(hundredths(x + y), 4); printf(" "); SHOWI(hundredths(x * y), 4); printf(" "); SHOWI(hundredths(x / y), 4); printf(" ");
    SHOWI(hundredths(xa), 4); printf(" "); SHOWI(hundredths(xm), 4); printf(" "); SHOWI(hundredths(-x), 4); printf("\n");
    v4df tiny = {1e16, 1.0, 1.0, -1e16};
    double tsum = tiny[0];
    for (int i = 1; i < 4; i++) tsum += tiny[i];
    v4si le = x <= y;
    v4sf sel;
    for (int i = 0; i < 4; i++) sel[i] = le[i] ? x[i] : y[i];
    printf("%d %d %s ", (int)(dot((v4df){1.0, 2.0, 3.0, 4.0}, (v4df){0.5, 0.25, 2.0, 1.0}) * 100.0), (int)tsum, b(any4(x > y)));
    SHOWI(sel == x, 4); printf("\n");

    v4df half = __builtin_convertvector(a, v4df) * 0.5;
    v4su bits, from;
    memcpy(&bits, &x, 16);
    memcpy(&from, &a, 16);
    v4sf back;
    memcpy(&back, &bits, 16);
    SHOWI(__builtin_convertvector(x, v4si), 4); printf(" "); SHOWI(__builtin_convertvector(half, v4si), 4); printf(" "); SHOW(bits, 4, "%u"); printf(" ");
    SHOW(from, 4, "%u"); printf(" "); SHOWI(hundredths(back), 4); printf("\n");

    int numbers[12] = {3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8};
    v4si v, v4;
    v8si v8;
    for (int i = 0; i < 4; i++) v[i] = numbers[3 + i];
    for (int i = 0; i < 8; i++) v8[i] = numbers[2 + i];
    for (int i = 0; i < 4; i++) v4[i] = numbers[6 + i];
    for (int i = 0; i < 4; i++) numbers[i] = v[i] * 10;
    for (int i = 0; i < 4; i++) numbers[8 + i] = v4[i] + 1;
    SHOWI(v, 4); printf(" "); SHOWI(v8, 8); printf(" "); SHOWI(v4, 4); printf(" %d%d %d%d\n", numbers[0], numbers[3], numbers[8], numbers[11]);

    Particle ball = {{0.0f, 1.0f, 2.0f, 3.0f}, {0.5f, -0.5f, 1.0f, 0.0f}};
    step(&ball, 2.0f);
    step(&ball, 0.5f);
    v4si many[3] = {a, bb, c};
    many[1] = many[1] + many[2];
    SHOWI(hundredths(ball.pos), 4); printf(" "); SHOWI(many[1], 4); printf(" %d ", many[2][3]); SHOWI(clamp((v8si){-5, 0, 5, 10, 15, 20, 25, 30}, 0, 20), 8); printf("\n");

    v16si wide = (v16si){1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16} * 3;
    v64u bytes = ((v64u){0} + 4) * 70;
    int wsum = 0, wmax = wide[0];
    unsigned char bsum = 0;
    for (int i = 0; i < 16; i++) {
        wsum += wide[i];
        if (wide[i] > wmax) wmax = wide[i];
    }
    for (int i = 0; i < 64; i++) bsum += bytes[i];
    printf("%d %d %d %d\n", wsum, wmax, bytes[63], bsum);
    return 0;
}
