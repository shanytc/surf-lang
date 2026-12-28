#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

/* (Surf's arithmetic on an int and a u32 is an i64's, and its comparisons see the numbers:
   written out here with int64_t) */
typedef int64_t i64;

typedef struct { uint32_t rgba; int hits; } Color;

static uint32_t seed = 2463534242u;
static unsigned int calls = 0;
static uint32_t limit = 4294967295u;

static uint32_t next(void) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    calls += 1;
    return seed;
}

static uint32_t hash(const char *text) {
    uint32_t h = 2166136261u;
    for (int i = 0; text[i] != 0; i++) {
        h ^= (unsigned char)text[i];
        h *= 16777619u;
    }
    return h;
}

static uint32_t halve(uint32_t n) { return n / 2; }
static uint32_t sum(uint32_t *values, int count) {
    uint32_t total = 0;
    for (int i = 0; i < count; i++) total += values[i];
    return total;
}
static int channel(Color c, int shift) { return (int)((c.rgba >> shift) & 255); }
static int digits(uint32_t n) {
    int count = 0;
    do {
        n = n / 10;
        count++;
    } while (n != 0);
    return count;
}

static void show(const uint32_t *v, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%u", i ? ", " : "", v[i]);
    printf("]");
}

int main(void) {
    uint32_t a = 4000000000u;
    uint32_t b = 5;
    unsigned c = 0xFFFFFFFFu;
    uint32_t d = 3000000000u;
    unsigned e = 100;

    printf("%u %u %u %u %u %d %d\n", a, b, c, d, e, (int)sizeof(uint32_t), (int)sizeof(unsigned int));
    printf("%u %u %u %u %u %u %u %u\n", a + b, a - b, b - 6, a * 2, a + a, c + 1, c * c, e - 101);
    printf("%u %u %u %u %u %u %u %u\n", a / 3, a % 7, c / 2, c % 10, a / b, b / a, c / c, d % a);
    printf("%u %u %u %u %u %u %u %u\n", a >> 4, a << 1, c >> 31, c >> 1, a >> 0, c << 31, a >> b, 1u << 31);
    printf("%u %u %u %u %u %u %.1f %s\n", a & 0xFF00, a | 1, a ^ c, ~a, ~b, c & 0x0F0F0F0F, a / 2.0, truth(a / 3.0 > 1e9));

    int minus = -1;
    int small = 7;
    printf("%s %s %s %s %s %s %s\n", truth(a > b), truth(a < b), truth(a == 4000000000u), truth(a != d), truth(c > a), truth(c >= 4294967295u), truth(b <= 5));
    printf("%s %s %s %s %s %s %s %s\n", truth((i64)a > minus), truth(minus < (i64)a), truth((i64)a > -1), truth((i64)b > small), truth(small > (i64)b),
           truth(minus < (i64)b), truth((i64)c == minus), truth(b == 5));
    printf("%s %s %s %s %s\n", truth(0 < b && b <= 5), truth((i64)b < small && small < (i64)a), truth(a > 2147483647u), truth(a > 2147483648u), truth(limit == c));

    printf("%lld %lld %lld %lld %lld %u %u %lld\n", (long long)((i64)a + minus), (long long)((i64)a + small), (long long)((i64)b - small), (long long)((i64)a * minus),
           (long long)(minus - (i64)a), b + 1, b - 6, (long long)((i64)b + -6));
    printf("%lld %lld %.1f %.1f %.1f\n", (long long)(-(i64)a), (long long)(-(i64)b), a + 1.5, b * 0.5, a - 0.5);

    int as_int = (int)a;
    uint8_t low = (uint8_t)a;
    int16_t short_part = (int16_t)a;
    double as_float = a;
    uint32_t from_int = (uint32_t)minus;
    uint32_t from_float = (uint32_t)3999999999.9;
    uint32_t from_char = 'A';
    int flag = a != 0;
    printf("%d %d %d %.1f %u %u %u %s\n", as_int, low, short_part, as_float, from_int, from_float, from_char, truth(flag));
    printf("%d %d %u %u %u %u %d %.1f\n", (int)a, (uint8_t)a, (uint32_t)minus, (uint32_t)-2, (uint32_t)small, (uint32_t)2.9, (int)c, (double)a);

    uint32_t total = 0;
    total += a;
    total += a;
    uint32_t wrapped = 1;
    wrapped = wrapped * a;
    printf("%u %u %u %u %d %d %d\n", total, wrapped, halve(a), halve(7), digits(a), digits(0), digits(c));

    uint32_t values[4] = {4000000000u, 4000000000u, 5, 0xDEADBEEF};
    show(values, 4);
    printf(" %u %d %u\n", sum(values, 4), 4, values[3] >> 16);
    uint32_t *p = &values[1];
    *p += 294967296u;
    p[1] = p[1] - 6;
    show(values, 4);
    printf(" %u %s\n", *p, truth(p[1] > p[0]));
    Color color = {0xFF8040C0, 2};
    color.rgba += 1;
    printf("Color { rgba: %u, hits: %d } %d %d %d %d\n", color.rgba, color.hits, channel(color, 24), channel(color, 16), channel(color, 8), channel(color, 0));

    int steps = 0;
    for (uint32_t i = 3; i > 0; i--) steps += i;
    uint32_t countdown = 2;
    while (countdown) {
        countdown -= 1;
        steps += 10;
    }
    for (uint32_t i = 4294967294u; i != 1; i++) steps += 100;
    printf("%d %u %u\n", steps, countdown, countdown - 1);

    printf("%u %u %u %u\n", hash(""), hash("a"), hash("surf"), hash("the quick brown fox"));
    uint32_t first = next();
    uint32_t second = next();
    uint32_t third = next() % 1000;
    printf("%u %u %u %u %s\n", first, second, third, calls, truth(seed > 0));

    uint32_t most = a > c ? a : c;
    printf("%u %u %u %lld %u %u\n", a < b ? a : b, a > b ? a : b, b > 3 ? b : 3, (long long)((i64)a < minus ? (i64)a : minus), a, most > b ? most : b);

    printf("%u|%12u|%3u|%.1f\n", a, a, b, (double)a);
    printf("%u %x %08X %u %d\n", a, a, b, c, b);

    uint32_t shifted[5] = {4294967295u, 2147483648u, 2863311530u, 65537u, 0u};
    for (int i = 0; i < 5; i++) {
        uint32_t v = shifted[i], sum = 0, turned = v;
        int last = 0;
        for (int n = 0; n < 32; n++) {
            sum = sum * 31 + (v >> n);
            turned ^= (turned >> ((n * 7) & 31)) | (v << ((32 - n) & 31));
            if ((v >> n) >= 3) last = n;
        }
        printf("%u %u %d %u %u %u %d\n", sum, turned, last, v, v >> 1, v >> 31, (int)(v >> last));
    }
    return 0;
}
