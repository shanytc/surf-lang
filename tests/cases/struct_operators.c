#include <stdio.h>

/* What operators.sf must print: each operator as a plain function call. */
typedef struct { double re, im; } Complex;
static Complex c_add(Complex a, Complex b) { Complex r = {a.re + b.re, a.im + b.im}; return r; }
static Complex c_sub(Complex a, Complex b) { Complex r = {a.re - b.re, a.im - b.im}; return r; }
static Complex c_mul(Complex a, Complex b) {
    Complex r = {a.re * b.re - a.im * b.im, a.re * b.im + a.im * b.re};
    return r;
}
static Complex c_neg(Complex a) { Complex r = {-a.re, -a.im}; return r; }
static int c_eq(Complex a, Complex b) { return a.re == b.re && a.im == b.im; }
static double c_norm(Complex a) { return a.re * a.re + a.im * a.im; }
static int hundredths(double x) { return (int)(x * 100.0); }
static void show(Complex z) { printf("%d,%d\n", hundredths(z.re), hundredths(z.im)); }
static const char *b(int x) { return x ? "true" : "false"; }

typedef struct { int n, d; } Frac;
static Frac frac(int n, int d) { Frac f = {n, d}; return f; }
static Frac f_add(Frac a, Frac o) { return frac(a.n * o.d + o.n * a.d, a.d * o.d); }
static Frac f_sub(Frac a, Frac o) { return frac(a.n * o.d - o.n * a.d, a.d * o.d); }
static Frac f_mul(Frac a, Frac o) { return frac(a.n * o.n, a.d * o.d); }
static Frac f_div(Frac a, Frac o) { return frac(a.n * o.d, a.d * o.n); }
static Frac f_neg(Frac a) { return frac(-a.n, a.d); }
static int f_eq(Frac a, Frac o) { return a.n * o.d == o.n * a.d; }
static int f_lt(Frac a, Frac o) { return a.n * o.d < o.n * a.d; }
static Frac twice(Frac f) { return f_add(f, f); }

static int counter = 0;
static int tick(int v) { counter = counter * 10 + v; return v; }
static int bits(int v) { counter = counter * 10 + v; return v; }

int main(void) {
    Complex i = {0.0, 1.0}, one = {1.0, 0.0};
    Complex z = c_add(c_mul(c_add(one, i), c_sub(one, i)), c_neg(i));
    show(z);
    show(c_mul(i, i));
    Complex p = one;
    for (int k = 0; k < 5; k++) p = c_mul(p, c_add(one, i));
    show(p);
    printf("%d %s %s %s\n", hundredths(c_norm(c_add(one, i))), b(c_eq(c_mul(i, i), c_neg(one))), b(!c_eq(i, i)),
           b(c_eq(z, c_add(one, i))));

    Frac half = frac(1, 2), third = frac(1, 3);
    Frac s = f_add(half, third);
    Frac t = f_sub(half, f_div(f_mul(third, half), third));
    Frac u = f_neg(s);
    printf("%d/%d %d/%d %d/%d\n", s.n, s.d, t.n, t.d, u.n, u.d);
    printf("%s %s %s\n", b(f_eq(half, frac(2, 4))), b(f_lt(third, half)), b(f_lt(half, third)));
    Frac sum = frac(0, 1);
    for (int k = 1; k <= 4; k++) sum = f_add(sum, frac(1, k * (k + 1)));
    Frac w = twice(f_add(half, third));
    printf("%d/%d %d/%d\n", sum.n, sum.d, w.n, w.d);
    if (f_lt(sum, f_add(half, half))) printf("below one\n");

    int a = 12, bb = 10;
    printf("%d %d %d %d %d\n", a & bb, a | bb, a ^ bb, a << 2, a >> 1);
    printf("%d %d %d %d %d %d\n", a % 5, a / 5, a * 3, a * 3 + 1, a + 7, (a * 100 + bb) * 100 + 3);
    printf("%s %s %s %s %s %s\n", b(a == bb), b(a != bb + 1000), b(a < bb), b(a <= bb), b(a > bb), b(a >= bb));

    counter = 0;
    int l = bits(4);
    int c = l & bits(6);
    int k2 = tick(2);
    int d = bits(3) * k2 + 1;
    int k5 = tick(5);
    int m = bits(1);
    int e = m * tick(2) + k5;
    printf("%d %d %d %d\n", c, d, e, counter);
    return 0;
}
