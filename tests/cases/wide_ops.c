#include <stdint.h>
#include <stdio.h>

typedef uint64_t u64;
typedef int64_t i64;
typedef uint32_t u32;

static u64 mix(u64 h, u64 value) { return (h ^ value) * 1099511628211ull; }
static u32 mix32(u32 h, u32 value) { return (h ^ value) * 16777619u; }
/* a signed number against an unsigned one, by value (as Surf compares them) */
static int less_su(i64 a, u64 b) { return a < 0 || (u64)a < b; }
static int less_us(u64 a, i64 b) { return b >= 0 && a < (u64)b; }

int main(void) {
    u64 state = 88172645463325252ull;
    u64 h = 14695981039346656037ull;
    u32 h32 = 2166136261u;
    for (int round = 0; round < 3000; round++) {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        u64 a = state;
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        u64 b = state >> (round % 64);
        if (round % 7 == 0) a = a >> 33;
        if (round % 11 == 0) b = b & 0xFFFF;
        i64 x = (i64)a;
        i64 y = (i64)b;
        if (round % 3 == 0) y = (i64)(0 - (u64)y);
        int count = round % 64;

        h = mix(h, a + b);
        h = mix(h, a - b);
        h = mix(h, a * b);
        if (b != 0) {
            h = mix(h, a / b);
            h = mix(h, a % b);
        }
        h = mix(h, a << count);
        h = mix(h, a >> count);
        h = mix(h, a & b);
        h = mix(h, a | b);
        h = mix(h, a ^ b);
        h = mix(h, ~a);
        h = mix(h, (u64)x + (u64)y);
        h = mix(h, (u64)x - (u64)y);
        h = mix(h, (u64)x * (u64)y);
        if (y != 0 && y != -1) {
            h = mix(h, (u64)(x / y));
            h = mix(h, (u64)(x % y));
        }
        h = mix(h, (u64)(x >> count));
        h = mix(h, 0 - (u64)x);
        int bits = (a < b) + (a <= b) * 2 + (a == b) * 4 + (x < y) * 8 + (x >= y) * 16 + less_su(x, b) * 32 + less_us(y, 0) * 0 + (!less_us(a, y) && !(y >= 0 && a == (u64)y)) * 64
                   + (x != y) * 128;
        h = mix(h, (u64)(i64)bits);
        double as_float = (double)a;
        h = mix(h, (u64)(as_float / 3.0));
        h = mix(h, (u64)(i64)((double)x / 7.0));
        u32 p = (u32)a;
        u32 q = (u32)b;
        int small = (int)x;
        h32 = mix32(h32, p + q);
        h32 = mix32(h32, p - q);
        h32 = mix32(h32, p * q);
        if (q != 0) {
            h32 = mix32(h32, p / q);
            h32 = mix32(h32, p % q);
        }
        h32 = mix32(h32, p >> (count % 32));
        h32 = mix32(h32, p << (count % 32));
        h32 = mix32(h32, (u32)((p < q) + (p >= q) * 2 + ((i64)small < (i64)p) * 4 + ((i64)q > (i64)small) * 8));
        h32 = mix32(h32, (u32)(p / 3.0));
        h = mix(h, (u64)((i64)p + small));
        if (round % 500 == 499) printf("%d %llu %u\n", round + 1, (unsigned long long)h, h32);
    }
    printf("%llu %u %llu\n", (unsigned long long)h, h32, (unsigned long long)state);
    return 0;
}
