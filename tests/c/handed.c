/* structs handed over and given back, of every size, by name and by address; functions that take `...` by address; the
   system's functions that take or give structs */
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#ifdef _WIN32
#include <windows.h>
#endif
static void show(const char *what, const void *p, int n) { const unsigned char *b = p; printf("%s", what); for (int i = 0; i < n; i++) printf(" %02x", b[i]); printf("\n"); }
typedef struct { unsigned char c[1]; } S1;
static S1 make1(int k) { S1 s; for (int i = 0; i < 1; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S1 turn1(int a, S1 s, double d, S1 t, long long w) { S1 r = s; s.c[0] += a; r.c[1-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S1 (*volatile turn1_p)(int, S1, double, S1, long long) = turn1;
static void test1(void) { S1 a = make1(5), b = make1(100), c = turn1(1, a, 2.5, b, 3ll << 40); show("1", &c, 1); c = turn1_p(2, b, 7.5, make1(1), 4ll << 40); show("1 at", &c, 1); show("kept", &b, 1); make1(3); turn1_p(1, a, 1, a, 1); printf("%d\n", make1(77).c[1-1]); }
typedef struct { unsigned char c[2]; } S2;
static S2 make2(int k) { S2 s; for (int i = 0; i < 2; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S2 turn2(int a, S2 s, double d, S2 t, long long w) { S2 r = s; s.c[0] += a; r.c[2-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S2 (*volatile turn2_p)(int, S2, double, S2, long long) = turn2;
static void test2(void) { S2 a = make2(5), b = make2(100), c = turn2(1, a, 2.5, b, 3ll << 40); show("2", &c, 2); c = turn2_p(2, b, 7.5, make2(1), 4ll << 40); show("2 at", &c, 2); show("kept", &b, 2); make2(3); turn2_p(1, a, 1, a, 1); printf("%d\n", make2(77).c[2-1]); }
typedef struct { unsigned char c[3]; } S3;
static S3 make3(int k) { S3 s; for (int i = 0; i < 3; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S3 turn3(int a, S3 s, double d, S3 t, long long w) { S3 r = s; s.c[0] += a; r.c[3-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S3 (*volatile turn3_p)(int, S3, double, S3, long long) = turn3;
static void test3(void) { S3 a = make3(5), b = make3(100), c = turn3(1, a, 2.5, b, 3ll << 40); show("3", &c, 3); c = turn3_p(2, b, 7.5, make3(1), 4ll << 40); show("3 at", &c, 3); show("kept", &b, 3); make3(3); turn3_p(1, a, 1, a, 1); printf("%d\n", make3(77).c[3-1]); }
typedef struct { unsigned char c[4]; } S4;
static S4 make4(int k) { S4 s; for (int i = 0; i < 4; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S4 turn4(int a, S4 s, double d, S4 t, long long w) { S4 r = s; s.c[0] += a; r.c[4-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S4 (*volatile turn4_p)(int, S4, double, S4, long long) = turn4;
static void test4(void) { S4 a = make4(5), b = make4(100), c = turn4(1, a, 2.5, b, 3ll << 40); show("4", &c, 4); c = turn4_p(2, b, 7.5, make4(1), 4ll << 40); show("4 at", &c, 4); show("kept", &b, 4); make4(3); turn4_p(1, a, 1, a, 1); printf("%d\n", make4(77).c[4-1]); }
typedef struct { unsigned char c[5]; } S5;
static S5 make5(int k) { S5 s; for (int i = 0; i < 5; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S5 turn5(int a, S5 s, double d, S5 t, long long w) { S5 r = s; s.c[0] += a; r.c[5-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S5 (*volatile turn5_p)(int, S5, double, S5, long long) = turn5;
static void test5(void) { S5 a = make5(5), b = make5(100), c = turn5(1, a, 2.5, b, 3ll << 40); show("5", &c, 5); c = turn5_p(2, b, 7.5, make5(1), 4ll << 40); show("5 at", &c, 5); show("kept", &b, 5); make5(3); turn5_p(1, a, 1, a, 1); printf("%d\n", make5(77).c[5-1]); }
typedef struct { unsigned char c[6]; } S6;
static S6 make6(int k) { S6 s; for (int i = 0; i < 6; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S6 turn6(int a, S6 s, double d, S6 t, long long w) { S6 r = s; s.c[0] += a; r.c[6-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S6 (*volatile turn6_p)(int, S6, double, S6, long long) = turn6;
static void test6(void) { S6 a = make6(5), b = make6(100), c = turn6(1, a, 2.5, b, 3ll << 40); show("6", &c, 6); c = turn6_p(2, b, 7.5, make6(1), 4ll << 40); show("6 at", &c, 6); show("kept", &b, 6); make6(3); turn6_p(1, a, 1, a, 1); printf("%d\n", make6(77).c[6-1]); }
typedef struct { unsigned char c[7]; } S7;
static S7 make7(int k) { S7 s; for (int i = 0; i < 7; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S7 turn7(int a, S7 s, double d, S7 t, long long w) { S7 r = s; s.c[0] += a; r.c[7-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S7 (*volatile turn7_p)(int, S7, double, S7, long long) = turn7;
static void test7(void) { S7 a = make7(5), b = make7(100), c = turn7(1, a, 2.5, b, 3ll << 40); show("7", &c, 7); c = turn7_p(2, b, 7.5, make7(1), 4ll << 40); show("7 at", &c, 7); show("kept", &b, 7); make7(3); turn7_p(1, a, 1, a, 1); printf("%d\n", make7(77).c[7-1]); }
typedef struct { unsigned char c[8]; } S8;
static S8 make8(int k) { S8 s; for (int i = 0; i < 8; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S8 turn8(int a, S8 s, double d, S8 t, long long w) { S8 r = s; s.c[0] += a; r.c[8-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S8 (*volatile turn8_p)(int, S8, double, S8, long long) = turn8;
static void test8(void) { S8 a = make8(5), b = make8(100), c = turn8(1, a, 2.5, b, 3ll << 40); show("8", &c, 8); c = turn8_p(2, b, 7.5, make8(1), 4ll << 40); show("8 at", &c, 8); show("kept", &b, 8); make8(3); turn8_p(1, a, 1, a, 1); printf("%d\n", make8(77).c[8-1]); }
typedef struct { unsigned char c[9]; } S9;
static S9 make9(int k) { S9 s; for (int i = 0; i < 9; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S9 turn9(int a, S9 s, double d, S9 t, long long w) { S9 r = s; s.c[0] += a; r.c[9-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S9 (*volatile turn9_p)(int, S9, double, S9, long long) = turn9;
static void test9(void) { S9 a = make9(5), b = make9(100), c = turn9(1, a, 2.5, b, 3ll << 40); show("9", &c, 9); c = turn9_p(2, b, 7.5, make9(1), 4ll << 40); show("9 at", &c, 9); show("kept", &b, 9); make9(3); turn9_p(1, a, 1, a, 1); printf("%d\n", make9(77).c[9-1]); }
typedef struct { unsigned char c[12]; } S12;
static S12 make12(int k) { S12 s; for (int i = 0; i < 12; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S12 turn12(int a, S12 s, double d, S12 t, long long w) { S12 r = s; s.c[0] += a; r.c[12-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S12 (*volatile turn12_p)(int, S12, double, S12, long long) = turn12;
static void test12(void) { S12 a = make12(5), b = make12(100), c = turn12(1, a, 2.5, b, 3ll << 40); show("12", &c, 12); c = turn12_p(2, b, 7.5, make12(1), 4ll << 40); show("12 at", &c, 12); show("kept", &b, 12); make12(3); turn12_p(1, a, 1, a, 1); printf("%d\n", make12(77).c[12-1]); }
typedef struct { unsigned char c[16]; } S16;
static S16 make16(int k) { S16 s; for (int i = 0; i < 16; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S16 turn16(int a, S16 s, double d, S16 t, long long w) { S16 r = s; s.c[0] += a; r.c[16-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S16 (*volatile turn16_p)(int, S16, double, S16, long long) = turn16;
static void test16(void) { S16 a = make16(5), b = make16(100), c = turn16(1, a, 2.5, b, 3ll << 40); show("16", &c, 16); c = turn16_p(2, b, 7.5, make16(1), 4ll << 40); show("16 at", &c, 16); show("kept", &b, 16); make16(3); turn16_p(1, a, 1, a, 1); printf("%d\n", make16(77).c[16-1]); }
typedef struct { unsigned char c[20]; } S20;
static S20 make20(int k) { S20 s; for (int i = 0; i < 20; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S20 turn20(int a, S20 s, double d, S20 t, long long w) { S20 r = s; s.c[0] += a; r.c[20-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S20 (*volatile turn20_p)(int, S20, double, S20, long long) = turn20;
static void test20(void) { S20 a = make20(5), b = make20(100), c = turn20(1, a, 2.5, b, 3ll << 40); show("20", &c, 20); c = turn20_p(2, b, 7.5, make20(1), 4ll << 40); show("20 at", &c, 20); show("kept", &b, 20); make20(3); turn20_p(1, a, 1, a, 1); printf("%d\n", make20(77).c[20-1]); }
typedef struct { unsigned char c[24]; } S24;
static S24 make24(int k) { S24 s; for (int i = 0; i < 24; i++) s.c[i] = (unsigned char)(k + 3 * i); return s; }
static S24 turn24(int a, S24 s, double d, S24 t, long long w) { S24 r = s; s.c[0] += a; r.c[24-1] ^= t.c[0]; r.c[0] += s.c[0] + (int)d + (int)(w >> 40); t.c[0] = 9; return r; }
static S24 (*volatile turn24_p)(int, S24, double, S24, long long) = turn24;
static void test24(void) { S24 a = make24(5), b = make24(100), c = turn24(1, a, 2.5, b, 3ll << 40); show("24", &c, 24); c = turn24_p(2, b, 7.5, make24(1), 4ll << 40); show("24 at", &c, 24); show("kept", &b, 24); make24(3); turn24_p(1, a, 1, a, 1); printf("%d\n", make24(77).c[24-1]); }
typedef struct { float x, y; } P2; typedef struct { double a, b; } D2; typedef struct { int a; short b; char c; } Mix; typedef union { long long all; struct { int low, high; } part; } Both;
static P2 plus(P2 a, P2 b) { P2 r = {a.x + b.x, a.y + b.y}; return r; }
static D2 swap(D2 d) { return (D2){d.b, d.a}; }
static Mix mixed(Mix m, int k) { m.a += k; m.b -= k; m.c = 'z'; return m; }
static Both both(Both b) { b.part.high++; return b; }
static Mix early(int k) { if (k) return (Mix){k, 2, 'c'}; Mix m = {7, 8, 'd'}; return m; }
static int one(const char *f, ...) { va_list l; va_start(l, f); int n = vprintf(f, l); va_end(l); return n; }
static double sum(int n, ...) { va_list l; va_start(l, n); double t = 0; for (int i = 0; i < n; i++) t += i % 2 ? va_arg(l, double) : va_arg(l, int); va_end(l); return t; }
static long long three(int a, double b, long long c, ...) { va_list l; va_start(l, c); long long t = a + (long long)b + c; for (int k; (k = va_arg(l, int)) != 0;) t = t * 10 + k; va_end(l); return t; }
static long long four(int a, double b, long long c, const char *d, ...) { va_list l, m; va_start(l, d); va_copy(m, l); long long t = a + (long long)b + c + d[0]; for (int k; (k = va_arg(l, int)) != 0;) t = t * 10 + k; t += va_arg(m, int); va_end(l); return t; }
static double six(int a, double b, long long c, const char *d, float e, int g, ...) { va_list l; va_start(l, g); double t = a + b + c + d[1] + e + g; t += va_arg(l, double); t += va_arg(l, long long); t += va_arg(l, int); va_end(l); return t; }
static S24 wide_too(int a, ...) { va_list l; va_start(l, a); S24 s = va_arg(l, S24); Mix m = va_arg(l, Mix); S3 t = va_arg(l, S3); S2 u = va_arg(l, S2); va_end(l); s.c[0] = a + m.a + t.c[1] + u.c[1]; return s; }
static int (*ones[])(const char *, ...) = {one, printf};
static const struct { const char *name; double (*f)(int, ...); } table[] = {{"sum", sum}};
static int by_first(const void *a, const void *b) { return ((const Mix *)a)->a - ((const Mix *)b)->a; }
int main(void) {
    test1(); test2(); test3(); test4(); test5(); test6(); test7(); test8(); test9(); test12(); test16(); test20(); test24();
    P2 p = plus((P2){1, 2}, (P2){0.5f, -4}); P2 (*pp)(P2, P2) = plus; p = pp(p, p); printf("%g %g\n", p.x, p.y);
    D2 d = swap((D2){1.5, 2.5}); D2 (*dp)(D2) = swap; d = dp(dp(dp(d))); printf("%g %g\n", d.a, d.b);
    Mix m = mixed((Mix){1, 2, 'a'}, 5); Mix (*mp)(Mix, int) = mixed; m = mp(mp(m, 1), 10); printf("%d %d %c %d %d\n", m.a, m.b, m.c, early(0).a, early(3).a);
    Both b = {.all = 1ll << 33 | 5}; b = both(both(b)); printf("%lld %d\n", b.all, both(b).part.low);
    for (int i = 0; i < 2; i++) ones[i]("%d %s %g %lld %c %d %g\n", i, "text", 2.5, 1ll << 40, 'x', -1, 1e300);
    int (*q)(const char *, ...) = one; q("nothing else\n"); (*q)("%d\n", q == ones[0]); one("%d by name %g\n", 1, 0.1);
    printf("%g %g %g\n", table[0].f(5, 1, 2.5, 3, 4.5, 5), table[0].f(0), sum(3, 1, 2.0, 3));
    long long (*t3)(int, double, long long, ...) = three; long long (*t4)(int, double, long long, const char *, ...) = four; double (*t6)(int, double, long long, const char *, float, int, ...) = six;
    printf("%lld %lld\n", t3(1, 2.5, 1ll << 33, 1, 2, 3, 0), three(1, 2.5, 1ll << 33, 1, 2, 3, 0));
    printf("%lld %lld\n", t4(1, 2.5, 1ll << 33, "a", 1, 2, 3, 0), four(1, 2.5, 1ll << 33, "a", 1, 2, 3, 0));
    printf("%.10g %.10g\n", t6(1, 2.5, 1ll << 33, "ab", 0.25f, 7, 0.125, 1ll << 35, -3), six(1, 2.5, 1ll << 33, "ab", 0.25f, 7, 0.125, 1ll << 35, -3));
    S24 (*w)(int, ...) = wide_too; S24 s = w(3, make24(50), m, make3(20), make2(7)); show("in the rest", &s, 24); s = wide_too(3, make24(50), m, make3(20), make2(7)); show("by name", &s, 24);
    div_t v = div(17, 5); div_t (*vp)(int, int) = div; printf("%d %d", v.quot, v.rem); v = vp(-17, 5); printf(" %d %d\n", v.quot, v.rem);
    lldiv_t l = lldiv(1000000000007ll, 10); lldiv_t (*lp)(long long, long long) = lldiv; printf("%lld %lld", l.quot, l.rem); l = lp(-7, 2); printf(" %lld %lld\n", l.quot, l.rem);
    int x = 0; float f = 0; char c = 0; int (*sc)(const char *, const char *, ...) = sscanf; int n = sc("12 3.5 k", "%d %f %c", &x, &f, &c); printf("%d %d %g %c\n", n, x, f, c);
    char text[80]; int (*sp)(char *, const char *, ...) = sprintf; int (*sn)(char *, size_t, const char *, ...) = snprintf; n = sp(text, "%d-%s-%.3f", 5, "ab", 1.25); printf("%d %s\n", n, text); n = sn(text, 5, "%d-%s", 12345, "ab"); printf("%d %s\n", n, text);
    Mix many[] = {{3, 1, 'a'}, {1, 2, 'b'}, {2, 3, 'c'}}; qsort(many, 3, sizeof(Mix), by_first); for (int i = 0; i < 3; i++) printf("%c", many[i].c); printf("\n");
#ifdef _WIN32
    HANDLE h = CreateFileA("handed.tmp", GENERIC_READ | GENERIC_WRITE, 0, 0, CREATE_ALWAYS, FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE, 0);
    LARGE_INTEGER at, now; at.QuadPart = 5000; int ok = SetFilePointerEx(h, at, &now, FILE_BEGIN); printf("%d %lld\n", ok, now.QuadPart);
    static BOOL (WINAPI *move)(HANDLE, LARGE_INTEGER, PLARGE_INTEGER, DWORD) = SetFilePointerEx; at.QuadPart = -123; ok = move(h, at, &now, FILE_CURRENT); printf("%d %lld\n", ok, now.QuadPart);
    CloseHandle(h);
#endif
    return 0;
}
