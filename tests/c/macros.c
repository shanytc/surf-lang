// What the preprocessor does.
#include <stdio.h>
#define PLUS(a, b) ((a) + (b))
#define TEXT(x) #x
#define TEXT_OF(x) TEXT(x)
#define JOIN(a, b) a##b
#define JOINED(a, b) JOIN(a, b)
#define SAY(format, ...) printf("<" format ">\n", ##__VA_ARGS__)
#define COUNT(...) (sizeof((int[]){__VA_ARGS__}) / sizeof(int))
#define VERSION 3
#define SWAP(T, a, b) do { T t = a; a = b; b = t; } while (0)
#define LIST X(one, 1) X(two, 2) X(three, 3)
#define X(name, n) name = n,
enum { LIST };
#undef X
#define X(name, n) case n: return #name;
static const char *name_of(int n) { switch (n) { LIST } return "?"; }
#undef X
#define EMPTY
#define SELF SELF + 1
#define f(x) x * g
#define g(x) x + f
static int SELF_value = 4;
#if VERSION > 2 && defined(EMPTY) && !defined(NOTHING)
#define BIG 1
#elif VERSION == 2
#error "not this"
#else
#error "nor this"
#endif
#ifndef BIG
#error "BIG"
#endif
#if (1 ? -1 : 0u) > 0
#define UNSIGNED "unsigned"
#else
#define UNSIGNED "signed"
#endif
#if 'a' == 97 && 0x10 == 16 && 10 / 3 == 3 && ~0 == -1
#define SUMS "right"
#else
#define SUMS "wrong"
#endif

int main(void) {
    printf("%d\n", PLUS(1, 2) * PLUS(3, PLUS(4, 5)));
    printf("%s %s %s\n", TEXT(a + "b\n"), TEXT(VERSION), TEXT_OF(VERSION));
    int JOINED(x, VERSION) = 7;
    printf("%d %d\n", x3, JOIN(1, 2));
    SAY("none");
    SAY("%d", 1);
    SAY("%s %d", "two", 2);
    printf("%d\n", (int)COUNT(1, 2, 3, 4));
    int a = 1, b = 2;
    if (a) SWAP(int, a, b); else puts("no");
    printf("%d %d %s %s\n", a, b, name_of(two), name_of(9));
    printf("%d %d\n", one + two + three, __LINE__);
    printf("%s %s\n", UNSIGNED, SUMS);
    printf("%s\n", TEXT(f(2)(9)));
    printf("%s\n", TEXT_OF(f(2)(9)));
    printf("%s\n", TEXT_OF(SELF));
    printf("%d\n", SELF_value EMPTY);
#line 500 "other.c"
    printf("%d %s\n", __LINE__, __FILE__);
    printf("a\
b\n"); // a comment \
that goes on
    printf("%s\n", __func__);
    /* one */ puts("after" /* two */ " it");
    return 0;
}
