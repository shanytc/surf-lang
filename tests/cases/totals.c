#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
static int32_t u8_int(uint8_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (int32_t)a[i]; return (int32_t)s; }
static uint32_t u8_u32(uint8_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (uint32_t)a[i]; return (uint32_t)s; }
static int64_t u8_i64(uint8_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t u8_u64(uint8_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
static int32_t i8_int(int8_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (int32_t)a[i]; return (int32_t)s; }
static uint32_t i8_u32(int8_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (uint32_t)a[i]; return (uint32_t)s; }
static int64_t i8_i64(int8_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t i8_u64(int8_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
static int32_t u16_int(uint16_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (int32_t)a[i]; return (int32_t)s; }
static uint32_t u16_u32(uint16_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (uint32_t)a[i]; return (uint32_t)s; }
static int64_t u16_i64(uint16_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t u16_u64(uint16_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
static int32_t i16_int(int16_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (int32_t)a[i]; return (int32_t)s; }
static uint32_t i16_u32(int16_t *a, int from, int to) { uint32_t s = 5; for (int i = from; i < to; i++) s += (uint32_t)a[i]; return (uint32_t)s; }
static int64_t i16_i64(int16_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t i16_u64(int16_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
static int64_t int_i64(int32_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t int_u64(int32_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
static int64_t u32_i64(uint32_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (int64_t)a[i]; return (int64_t)s; }
static uint64_t u32_u64(uint32_t *a, int from, int to) { uint64_t s = 5; for (int i = from; i < to; i++) s += (uint64_t)a[i]; return (uint64_t)s; }
int main(void) {
    uint32_t x = 12345;
    static uint8_t v_u8[1000];
    static int8_t v_i8[1000];
    static uint16_t v_u16[1000];
    static int16_t v_i16[1000];
    static int32_t v_int[1000];
    static uint32_t v_u32[1000];
    for (int i = 0; i < 1000; i++) {
        x = x * 1103515245 + 12345;
        uint32_t y = i % 5 == 0 ? 0xffffffffu : i % 7 == 0 ? 0x80808080u : i % 11 == 0 ? 0x7f7f7f7fu : x ^ (x >> 15);
        v_u8[i] = (uint8_t)y;
        v_i8[i] = (int8_t)y;
        v_u16[i] = (uint16_t)y;
        v_i16[i] = (int16_t)y;
        v_int[i] = (int32_t)y;
        v_u32[i] = (uint32_t)y;
    }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u8_int(v_u8, k % 9, k); printf("u8_int %d %d %llu\n", (int)u8_int(v_u8, 0, 1000), (int)u8_int(v_u8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u8_u32(v_u8, k % 9, k); printf("u8_u32 %u %u %llu\n", (unsigned)u8_u32(v_u8, 0, 1000), (unsigned)u8_u32(v_u8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u8_i64(v_u8, k % 9, k); printf("u8_i64 %lld %lld %llu\n", (long long)u8_i64(v_u8, 0, 1000), (long long)u8_i64(v_u8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u8_u64(v_u8, k % 9, k); printf("u8_u64 %llu %llu %llu\n", (unsigned long long)u8_u64(v_u8, 0, 1000), (unsigned long long)u8_u64(v_u8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i8_int(v_i8, k % 9, k); printf("i8_int %d %d %llu\n", (int)i8_int(v_i8, 0, 1000), (int)i8_int(v_i8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i8_u32(v_i8, k % 9, k); printf("i8_u32 %u %u %llu\n", (unsigned)i8_u32(v_i8, 0, 1000), (unsigned)i8_u32(v_i8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i8_i64(v_i8, k % 9, k); printf("i8_i64 %lld %lld %llu\n", (long long)i8_i64(v_i8, 0, 1000), (long long)i8_i64(v_i8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i8_u64(v_i8, k % 9, k); printf("i8_u64 %llu %llu %llu\n", (unsigned long long)i8_u64(v_i8, 0, 1000), (unsigned long long)i8_u64(v_i8, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u16_int(v_u16, k % 9, k); printf("u16_int %d %d %llu\n", (int)u16_int(v_u16, 0, 1000), (int)u16_int(v_u16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u16_u32(v_u16, k % 9, k); printf("u16_u32 %u %u %llu\n", (unsigned)u16_u32(v_u16, 0, 1000), (unsigned)u16_u32(v_u16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u16_i64(v_u16, k % 9, k); printf("u16_i64 %lld %lld %llu\n", (long long)u16_i64(v_u16, 0, 1000), (long long)u16_i64(v_u16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u16_u64(v_u16, k % 9, k); printf("u16_u64 %llu %llu %llu\n", (unsigned long long)u16_u64(v_u16, 0, 1000), (unsigned long long)u16_u64(v_u16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i16_int(v_i16, k % 9, k); printf("i16_int %d %d %llu\n", (int)i16_int(v_i16, 0, 1000), (int)i16_int(v_i16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i16_u32(v_i16, k % 9, k); printf("i16_u32 %u %u %llu\n", (unsigned)i16_u32(v_i16, 0, 1000), (unsigned)i16_u32(v_i16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i16_i64(v_i16, k % 9, k); printf("i16_i64 %lld %lld %llu\n", (long long)i16_i64(v_i16, 0, 1000), (long long)i16_i64(v_i16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)i16_u64(v_i16, k % 9, k); printf("i16_u64 %llu %llu %llu\n", (unsigned long long)i16_u64(v_i16, 0, 1000), (unsigned long long)i16_u64(v_i16, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)int_i64(v_int, k % 9, k); printf("int_i64 %lld %lld %llu\n", (long long)int_i64(v_int, 0, 1000), (long long)int_i64(v_int, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)int_u64(v_int, k % 9, k); printf("int_u64 %llu %llu %llu\n", (unsigned long long)int_u64(v_int, 0, 1000), (unsigned long long)int_u64(v_int, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u32_i64(v_u32, k % 9, k); printf("u32_i64 %lld %lld %llu\n", (long long)u32_i64(v_u32, 0, 1000), (long long)u32_i64(v_u32, 3, 3), (unsigned long long)h); }
    { uint64_t h = 0; for (int k = 0; k < 200; k++) h = h * 31 + (uint64_t)u32_u64(v_u32, k % 9, k); printf("u32_u64 %llu %llu %llu\n", (unsigned long long)u32_u64(v_u32, 0, 1000), (unsigned long long)u32_u64(v_u32, 3, 3), (unsigned long long)h); }
}
