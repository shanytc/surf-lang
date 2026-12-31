/* functions called by address, whatever they give, their results used or not */
#include <stdio.h>
struct S { int a, b, c; };
typedef void (*F)(void);
static int calls;
#define ONE(name, T, value, format, shown) \
    static T name(int k) { calls += k; T r = value; return r; } \
    static T (*volatile name##_p)(int) = name; \
    static void test_##name(void) { T (*q)(int) = name; int k = 3; name##_p(k); (void)q(k); k = 1, q(k); T x = q(k + 1); x = calls & 1 ? name##_p(1) : q(2); printf(#name " " format " %d\n", shown, calls); }
static int there[3] = {7, 8, 9};
static struct S s = {1, 2, 3};
static void nothing(void) { calls += 100; }
ONE(address, void *, &there[1], "%d", *(int *)x)
ONE(text, const char *, "text", "%s", x)
ONE(letter, char, 'x', "%c", x)
ONE(small, signed char, -3, "%d", x)
ONE(byte, unsigned char, 253, "%d", x)
ONE(half, short, -300, "%d", x)
ONE(uhalf, unsigned short, 65000, "%d", x)
ONE(plain, unsigned, 4000000000u, "%u", x)
ONE(wide, long long, -(1ll << 50), "%lld", x)
ONE(uwide, unsigned long long, 1ull << 63, "%llu", x)
ONE(single, float, 1.5f, "%g", x)
ONE(twice, double, -2.25, "%g", x)
ONE(truth, _Bool, k > 0, "%d", x)
ONE(whole, struct S, s, "%d", x.c)
ONE(at, struct S *, &s, "%d", x->b)
ONE(code, F, nothing, "%d", x == nothing)
int main(void) {
    test_address(); test_text(); test_letter(); test_small(); test_byte(); test_half(); test_uhalf(); test_plain(); test_wide(); test_uwide();
    test_single(); test_twice(); test_truth(); test_whole(); test_at(); test_code();
    printf("%d\n", calls);
    return 0;
}
