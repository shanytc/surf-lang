#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

typedef int64_t i64;
typedef uint64_t u64;
/* (printf's `%lld` and `%llu` take these) */
typedef long long ll;
typedef unsigned long long ull;

typedef struct { int id; i64 balance; u64 visits; int open; } Account;

static i64 total_made = 0;
static u64 world = 8000000000ull;
#define BIG 9223372036854775807ll

/* (wrapping 64-bit arithmetic, as Surf's: through unsigned numbers, which C lets wrap) */
static i64 add(i64 a, i64 b) { return (i64)((u64)a + (u64)b); }
static i64 sub(i64 a, i64 b) { return (i64)((u64)a - (u64)b); }
static i64 mul(i64 a, i64 b) { return (i64)((u64)a * (u64)b); }
static i64 shl(i64 a, int n) { return (i64)((u64)a << n); }

static i64 factorial(int n) {
    if (n <= 1) return 1;
    return n * factorial(n - 1);
}
static u64 fibonacci(int n) {
    u64 a = 0, b = 1;
    for (int i = 0; i < n; i++) {
        u64 next = a + b;
        a = b;
        b = next;
    }
    return a;
}
static i64 gcd(i64 a, i64 b) {
    while (b != 0) {
        i64 rest = a % b;
        a = b;
        b = rest;
    }
    return a;
}
static u64 hash(const char *text) {
    u64 h = 14695981039346656037ull;
    for (int i = 0; text[i] != 0; i++) {
        h ^= (unsigned char)text[i];
        h *= 1099511628211ull;
    }
    return h;
}
static i64 spend(i64 amount, Account *from) {
    amount *= 2;
    from->balance -= amount;
    from->visits += 1;
    total_made += 1;
    return from->balance;
}
static i64 sum(i64 *values, int count) {
    i64 total = 0;
    for (int i = 0; i < count; i++) total += values[i];
    return total;
}
static u64 power(u64 base, int times) {
    u64 result = 1;
    for (int i = 0; i < times; i++) result *= base;
    return result;
}
static void show(const i64 *v, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%lld", i ? ", " : "", (ll)v[i]);
    printf("]");
}
/* a signed number against an unsigned one, by value */
static int less_su(i64 a, u64 b) { return a < 0 || (u64)a < b; }
static int same_su(i64 a, u64 b) { return a >= 0 && (u64)a == b; }

int main(void) {
    i64 a = 5000000000ll;
    i64 b = -3;
    i64 c = 123456789012345ll;
    i64 d = 10000000000ll;
    i64 e = -9223372036854775807ll;
    u64 big = 18446744073709551615ull;
    u64 one = 1;
    u64 size = 4294967296ull;
    i64 f = 7;
    u64 g = 0xFFFFFFFFFFull;
    i64 h = 1000000;

    printf("%lld %lld %lld %lld %lld %llu %llu %llu %lld %llu %lld\n", (ll)a, (ll)b, (ll)c, (ll)d, (ll)e, (ull)big, (ull)one, (ull)size, (ll)f, (ull)g, (ll)h);
    /* (an Account is 32 bytes in Surf on every system: its 64-bit fields are at multiples of 8) */
    printf("%d %d %d %d %d %d %lld\n", 8, 8, 8, 8, 32, 24, (ll)BIG);

    printf("%lld %lld %lld %lld %lld %lld %lld %lld %lld %lld\n", (ll)(a + b), (ll)(a - b), (ll)(a * b), (ll)mul(a, a), (ll)(c * 1000), (ll)(d + d), (ll)(e - 1), (ll)sub(e, 2),
           (ll)-a, (ll)-e);
    printf("%lld %lld %lld %lld %lld %lld %lld %lld %lld\n", (ll)(a / b), (ll)(a % b), (ll)(-a / 7), (ll)(-a % 7), (ll)(a / -7), (ll)(c / a), (ll)(c % a), (ll)(e / 2), (ll)(h * h * h));
    printf("%llu %llu %llu %llu %llu %llu %llu %llu\n", (ull)(big + one), (ull)(big - one), (ull)(big * big), (ull)(big / 3), (ull)(big % 1000), (ull)(big / big), (ull)(size * size),
           (ull)(size - 1));
    printf("%lld %lld %lld %lld %llu %llu %llu %lld %lld\n", (ll)shl(a, 3), (ll)(a >> 2), (ll)(b >> 1), (ll)shl(b, 62), (ull)(big >> 63), (ull)(big << 63), (ull)(one << 40), (ll)(e >> 62),
           (ll)(a >> 40));
    printf("%lld %lld %lld %lld %llu %llu %lld %.1f %s\n", (ll)(a & 0xFFFFFFFFll), (ll)(a | 1), (ll)(a ^ b), (ll)~a, (ull)~big, (ull)(big & 0xFF), (ll)(c & -c), a / 4.0,
           truth(big / 2.0 > 9e18));

    int n = 7;
    uint32_t u = 4000000000u;
    printf("%lld %lld %lld %lld %lld %llu %llu %lld %lld\n", (ll)(a + n), (ll)(n - a), (ll)(a * n), (ll)(a + u), (ll)mul(u, a), (ull)(big - 5), (ull)(one + u), (ll)(a + 1),
           (ll)(n + 5000000000ll));
    printf("%s %s %s %s %s %s %s %s %s\n", truth(a == 5000000000ll), truth(a > n), truth(b < n), truth(a != b), truth(a >= a), truth(big > one), truth(c <= a), truth(u < a),
           truth(n == 7));
    printf("%s %s %s %s %s %s %s %s %s\n", truth(less_su(b, big)), truth(less_su(b, big)), truth(same_su(b, big)), truth(less_su(a, big)), truth(less_su(e, one)),
           truth(less_su(n, big)), truth(less_su(n, one)), truth(one >= 1), truth(less_su(-1, one)));
    printf("%s %s %s\n", truth(0 < a && a < d), truth(b < a && a <= a), truth(one < big && big > one));

    int low = (int)a;
    uint32_t low32 = (uint32_t)a;
    uint8_t byte = (uint8_t)c;
    double as_float = (double)c;
    i64 from_int = n;
    i64 from_minus = -n;
    u64 from_u32 = u;
    i64 from_float = (i64)-2.75e12;
    u64 from_big_float = (u64)1.5e19;
    int flag = a != 0;
    printf("%d %u %d %.1f %lld %lld %llu %lld %llu %s\n", low, low32, byte, as_float, (ll)from_int, (ll)from_minus, (ull)from_u32, (ll)from_float, (ull)from_big_float, truth(flag));
    printf("%d %llu %lld %lld %lld %.1f %s %.1f %d\n", (int)a, (ull)(u64)b, (ll)(i64)big, (ll)(i64)u, (ll)((i64)n * n), (double)a, "1.8446744073709552e+19", (double)b, (uint8_t)e);
    printf("%s %llu %d %d %c %s %s\n", truth((u64)b > 0), (ull)((u64)b >> 60), (int)(c / 1000000), (int16_t)a, (char)('A' + 0), truth(b != 0), truth(a - a != 0));

    i64 total = 0;
    for (int i = 0; i < 5; i++) total += a;
    u64 count = 0;
    count = count + one;
    printf("%lld %llu %s %s\n", (ll)total, (ull)count, truth(total > 2000000000), truth(total / 5 == a));

    int conditions = 0;
    if (a) conditions += 1;
    if (!(a - a)) conditions += 10;
    if (b && big) conditions += 100;
    if ((a - a) || one) conditions += 1000;
    i64 countdown = 3;
    while (countdown) {
        countdown -= 1;
        conditions += 10000;
    }
    printf("%d %lld %d %d %s %s\n", conditions, (ll)countdown, a ? 1 : 2, (a - a) ? 1 : 2, truth(!a), truth(a && b));

    printf("%lld %lld %llu %llu %lld %lld %llu %llu\n", (ll)factorial(20), (ll)factorial(5), (ull)fibonacci(90), (ull)fibonacci(93), (ll)gcd(1071, 462), (ll)gcd(a * 6, a * 4),
           (ull)power(3, 40), (ull)power(2, 63));
    printf("%llu %llu %llu\n", (ull)hash(""), (ull)hash("a"), (ull)hash("surf"));

    Account account = {7, 10000000000ll, 0, 1};
    i64 spent = 1500000000;
    i64 left = spend(spent, &account);
    left = spend(spent, &account);
    printf("Account { id: %d, balance: %lld, visits: %llu, open: %s } %lld %lld %lld %lld\n", account.id, (ll)account.balance, (ull)account.visits, truth(account.open), (ll)left,
           (ll)spent, (ll)total_made, (ll)(account.balance + (i64)account.visits));
    i64 values[4] = {1, -2, 3000000000ll, 4000000000000ll};
    show(values, 4);
    printf(" %lld %d %lld\n", (ll)sum(values, 4), 4, (ll)(values[3] / values[2]));
    i64 *p = &values[1];
    *p += 10;
    p[1] = p[1] * p[1];
    *(p + 2) -= 1;
    show(values, 4);
    printf(" %lld %s %d\n", (ll)*p, truth(p[1] > p[2]), (int)(p - &values[0]));
    u64 *heap = malloc(8 * sizeof(u64));
    for (int i = 0; i < 8; i++) heap[i] = power(10, i * 2);
    printf("%llu %llu %llu\n", (ull)heap[7], (ull)(heap[3] + heap[0]), (ull)(heap[7] / heap[6]));
    free(heap);
    world += 1;
    total_made += (i64)world;
    printf("%llu %lld %s %s\n", (ull)world, (ll)total_made, truth(world > (u64)BIG), truth(add(BIG, 1) < 0));

    i64 most = c > a ? c : a;
    printf("%lld %lld %lld %lld %llu %lld %lld\n", (ll)(b < 0 ? -b : b), (ll)(e < 0 ? -e : e), (ll)(a < b ? a : b), (ll)(a > b ? a : b), (ull)(big > one ? big : one), (ll)(a < n ? a : n),
           (ll)(most > d ? most : d));

    printf("%lld|%22llu|%4lld|%.2f|%lld\n", (ll)a, (ull)big, (ll)b, (double)c, (ll)a);
    printf("%lld %lld %llu %llx %d\n", (ll)a, (ll)b, (ull)big, (ull)g, n);
    return 0;
}
