// Numbers put together of bytes in either order, and memcpy, memmove and memset of a few.
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef struct { int a; short b; char c[9]; double d; } Mixed;

static uint32_t big4(const uint8_t *p) { return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3]; }
static uint32_t little4(const uint8_t *p) { return p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24; }
static int big2(const uint8_t *p) { return p[0] << 8 | p[1]; }
static int little2(const uint8_t *p) { return p[0] + (p[1] << 8); }
static int below2(const int8_t *p) { return p[0] << 8 | (uint8_t)p[1]; }
static int below4(const int8_t *p) { return p[0] | p[1] << 8 | p[2] << 16 | p[3] << 24; }
static uint64_t big8(const uint8_t *p) {
    uint64_t x = 0;
    x = (uint64_t)p[0] << 56; x += (uint64_t)p[1] << 48; x += (uint64_t)p[2] << 40; x += (uint64_t)p[3] << 32;
    x += (uint64_t)p[4] << 24; x += (uint64_t)p[5] << 16; x += (uint64_t)p[6] << 8; x += p[7];
    return x;
}
static uint64_t halves(const uint8_t *p) { return (uint64_t)big4(p) << 32 | big4(p + 4); }
static uint64_t crossed(const uint8_t *p) { return (uint64_t)little4(p + 4) << 32 | little4(p); }
static uint32_t skipped(const uint8_t *p) { return (uint32_t)p[0] << 24 | p[1] << 16 | p[2] << 8 | p[4]; }
static uint32_t summed(const uint8_t *p) { return ((uint32_t)p[0] << 8) + p[1] + p[2]; }
static uint32_t changed(uint8_t *p) { uint32_t x = p[1]; p[0] ^= 85; x |= p[0] << 8; return x; }
static uint32_t turned4(uint32_t x) { return x >> 24 | (x >> 8 & 0xff00) | (x << 8 & 0xff0000) | x << 24; }
static uint16_t turned2(uint16_t x) { return (uint16_t)(x >> 8 | x << 8); }
static uint64_t turned8(uint64_t x) {
    x = x << 32 | x >> 32;
    x = (x & 0x0000ffff0000ffffull) << 16 | (x & 0xffff0000ffff0000ull) >> 16;
    return (x & 0x00ff00ff00ff00ffull) << 8 | (x & 0xff00ff00ff00ff00ull) >> 8;
}
static void put4(uint8_t *p, uint32_t v) { p[0] = v >> 24; p[1] = v >> 16; p[2] = v >> 8; p[3] = v; }

int main(void) {
    uint8_t bytes[64];
    uint32_t n = 2463534242u;
    for (int i = 0; i < 64; i++) {
        n ^= n << 13; n ^= n >> 17; n ^= n << 5;
        bytes[i] = n >> 9;
    }
    for (int i = 0; i < 40; i += 3) {
        const uint8_t *p = bytes + i;
        printf("%d %u %u %d %d %d %d\n", i, big4(p), little4(p), big2(p), little2(p), below2((const int8_t *)p), below4((const int8_t *)p));
        printf("%llu %llu %llu %u %u\n", big8(p), halves(p), crossed(p), skipped(p), summed(p));
        printf("%u %u %llu\n", turned4(big4(p)), turned2((uint16_t)big2(p)), turned8(big8(p)));
        printf("%u\n", changed(bytes + i + 1));
        put4(bytes + i, big4(p) * 31 + 7);
    }

    uint64_t whole; double real; float small; int32_t signed_one; uint8_t one; Mixed m, other;
    memcpy(&whole, bytes + 3, 8); memcpy(&signed_one, bytes + 5, sizeof signed_one); memcpy(&one, bytes + 9, 1);
    printf("%llu %d %u\n", whole, signed_one, one);
    whole = 0x400921fb54442d18ull; memcpy(&real, &whole, sizeof real); printf("%.17g\n", real);
    uint32_t bits = 0x7fa00001; memcpy(&small, &bits, 4); memcpy(&n, &small, 4); printf("%x\n", n);
    real = -0.1; memcpy(&whole, &real, 8); printf("%llx\n", whole);
    memset(&m, 0, sizeof m); m.a = 7; m.d = 2.5; memcpy(m.c, "abcdefg", 8);
    memcpy(&other, &m, sizeof m); memset(&other.b, 255, 2); memset(other.c + 1, 'z', 4); memset(other.c + 6, 0, 1);
    printf("%d %d %s %g %d\n", other.a, other.b, other.c, other.d, other.c[7]);
    memmove(bytes + 1, bytes, 8); memmove(bytes + 20, bytes + 21, 4); memmove(bytes + 30, bytes + 33, 16);
    uint8_t *end = memcpy(bytes + 50, bytes, 3), *p = bytes + 40;
    memcpy(p++, bytes + 2, 1); memcpy(p, "\1\2\3\4\5\6", 7);
    printf("%d %d:", (int)(end - bytes), (int)(p - bytes));
    for (int i = 0; i < 64; i++) printf(" %d", bytes[i]);
    int same = memset(bytes, 'x', 16) == bytes;
    same += memset(bytes + 16, 0, 1) == bytes + 16;
    printf("\n%d %d %d\n", same, (int)strlen((char *)bytes), bytes[15]);
    return 0;
}
