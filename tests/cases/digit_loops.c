#include <stdint.h>
#include <stdio.h>

static uint64_t a3(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 3 + (*p - 48); p++; } return n * 256 + *p; }
static int b3(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 3 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c3(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 3 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a5(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 5 + (*p - 48); p++; } return n * 256 + *p; }
static int b5(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 5 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c5(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 5 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a7(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 7 + (*p - 48); p++; } return n * 256 + *p; }
static int b7(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 7 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c7(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 7 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a9(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 9 + (*p - 48); p++; } return n * 256 + *p; }
static int b9(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 9 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c9(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 9 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a10(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 10 + (*p - 48); p++; } return n * 256 + *p; }
static int b10(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 10 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c10(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 10 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a12(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 12 + (*p - 48); p++; } return n * 256 + *p; }
static int b12(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 12 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c12(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 12 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a13(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 13 + (*p - 48); p++; } return n * 256 + *p; }
static int b13(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 13 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c13(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 13 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a16(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 16 + (*p - 48); p++; } return n * 256 + *p; }
static int b16(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 16 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c16(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 16 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a20(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 20 + (*p - 48); p++; } return n * 256 + *p; }
static int b20(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 20 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c20(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 20 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a31(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 31 + (*p - 48); p++; } return n * 256 + *p; }
static int b31(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 31 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c31(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 31 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a33(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 33 + (*p - 48); p++; } return n * 256 + *p; }
static int b33(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 33 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c33(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 33 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a36(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 36 + (*p - 48); p++; } return n * 256 + *p; }
static int b36(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 36 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c36(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 36 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a40(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 40 + (*p - 48); p++; } return n * 256 + *p; }
static int b40(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 40 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c40(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 40 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a72(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 72 + (*p - 48); p++; } return n * 256 + *p; }
static int b72(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 72 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c72(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 72 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a100(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 100 + (*p - 48); p++; } return n * 256 + *p; }
static int b100(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 100 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c100(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 100 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a131(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 131 + (*p - 48); p++; } return n * 256 + *p; }
static int b131(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 131 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c131(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 131 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a215(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 215 + (*p - 48); p++; } return n * 256 + *p; }
static int b215(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 215 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c215(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 215 + (uint32_t)c; p++; c = *p; } *last = c; return n; }
static uint64_t a216(const uint8_t *p) { uint64_t n = 3; while (*p >= 48) { n = n * 216 + (*p - 48); p++; } return n * 256 + *p; }
static int b216(const uint8_t *p, const uint8_t **end) { uint32_t n = 1; while (*p) { n = n * 216 + *p - 48; p++; } *end = p; return (int)n; }
static uint32_t c216(const int *p, int *last) { uint32_t n = 0; int c = *p; while (c < 1000) { n = n * 216 + (uint32_t)c; p++; c = *p; } *last = c; return n; }

int main(void) {
    uint8_t text[40]; int ints[40]; const uint8_t *end; int last;
    for (int many = 0; many < 14; many++) {
        for (int i = 0; i < many; i++) { text[i] = 48 + (i * 7 + many) % 10; ints[i] = (i * 377 + many) % 1000; }
        text[many] = 0; ints[many] = 1000 + many;
        uint64_t all = 0;
        all = all * 1000003 + a3(text); all = all * 1000003 + (uint32_t)b3(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c3(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a5(text); all = all * 1000003 + (uint32_t)b5(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c5(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a7(text); all = all * 1000003 + (uint32_t)b7(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c7(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a9(text); all = all * 1000003 + (uint32_t)b9(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c9(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a10(text); all = all * 1000003 + (uint32_t)b10(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c10(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a12(text); all = all * 1000003 + (uint32_t)b12(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c12(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a13(text); all = all * 1000003 + (uint32_t)b13(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c13(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a16(text); all = all * 1000003 + (uint32_t)b16(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c16(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a20(text); all = all * 1000003 + (uint32_t)b20(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c20(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a31(text); all = all * 1000003 + (uint32_t)b31(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c31(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a33(text); all = all * 1000003 + (uint32_t)b33(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c33(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a36(text); all = all * 1000003 + (uint32_t)b36(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c36(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a40(text); all = all * 1000003 + (uint32_t)b40(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c40(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a72(text); all = all * 1000003 + (uint32_t)b72(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c72(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a100(text); all = all * 1000003 + (uint32_t)b100(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c100(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a131(text); all = all * 1000003 + (uint32_t)b131(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c131(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a215(text); all = all * 1000003 + (uint32_t)b215(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c215(ints, &last); all += (uint64_t)last;
        all = all * 1000003 + a216(text); all = all * 1000003 + (uint32_t)b216(text, &end); all += (uint64_t)(end - text); all = all * 1000003 + c216(ints, &last); all += (uint64_t)last;
        printf("%d %llu\n", many, (unsigned long long)all);
    }
    return 0;
}
