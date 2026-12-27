#include <stdio.h>

typedef unsigned char u8;
typedef unsigned int u32;
typedef unsigned long long u64;

// Loops that go through a text and multiply in each round (see the .sf).
static u64 mixed(u8 *p, int end, int *length) {
    u8 *start = p;
    u64 hash = 0;
    while (*p != end) { hash = (hash ^ *p) * 0x9E3779B97F4A7C15ull; p++; }
    *length = (int)(p - start);
    return hash;
}
static u32 fnv(u8 *p) {
    u32 hash = 2166136261u;
    while (*p) { hash = (hash ^ *p) * 16777619u; p++; }
    return hash;
}
static u64 several(u8 *p) {
    u64 a = 7, b = 1;
    int last = 0, many = 0, c = *p;
    while (c > 32) {
        a = a * 1000003 + c;
        b = (b + a) ^ (b >> 7);
        last = c;
        many++;
        p++;
        c = *p;
    }
    return a * 31 + b * 7 + last * 1000 + many + *p;
}
static u64 stepped(u8 *p) {
    u64 hash = 5;
    while (p[0] != 46) { hash = (hash ^ p[1]) * 0x100000001B3ull; p += 2; }
    return hash;
}

int main(void) {
    u8 text[64], *p = text;
    int length = 0;
    for (int n = 0; n < 41; n++) {
        for (int i = 0; i < 64; i++) text[i] = (u8)(97 + (i * 7 + n) % 26);
        text[n] = 0;
        u64 a = mixed(p, 0, &length);
        printf("%d %llu %d %u %llu\n", n, a, length, fnv(p), several(p));
        text[n] = 59;
        a = mixed(p, 59, &length);
        printf("%llu %d\n", a, length);
        text[n & 62] = 46;
        printf("%llu\n", stepped(p));
    }
    return 0;
}
