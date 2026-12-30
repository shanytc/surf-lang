#include <stdio.h>
typedef unsigned char u8; typedef short i16; typedef long long i64; typedef unsigned long long u64;
static void any_u8(u8 *p, u8 *q, int from, int to) { for (int i = from; i < to; i++) p[i] = (u8)(q[i] ^ 5); }
static void w289_0_u8(u8 *p, u8 *q) { for (int i = 0; i < 289; i++) p[i] = (u8)(q[i] ^ 5); }
static void w289_3_u8(u8 *p, u8 *q) { for (int i = 3; i < 289; i++) p[i] = (u8)(q[i] ^ 5); }
static void w301_0_u8(u8 *p, u8 *q) { for (int i = 0; i < 301; i++) p[i] = (u8)(q[i] ^ 5); }
static void w301_3_u8(u8 *p, u8 *q) { for (int i = 3; i < 301; i++) p[i] = (u8)(q[i] ^ 5); }
static void any_i16(i16 *p, i16 *q, int from, int to) { for (int i = from; i < to; i++) p[i] = (i16)(q[i] * 3); }
static void w147_0_i16(i16 *p, i16 *q) { for (int i = 0; i < 147; i++) p[i] = (i16)(q[i] * 3); }
static void w147_3_i16(i16 *p, i16 *q) { for (int i = 3; i < 147; i++) p[i] = (i16)(q[i] * 3); }
static void w161_0_i16(i16 *p, i16 *q) { for (int i = 0; i < 161; i++) p[i] = (i16)(q[i] * 3); }
static void w161_3_i16(i16 *p, i16 *q) { for (int i = 3; i < 161; i++) p[i] = (i16)(q[i] * 3); }
static void any_int(int *p, int *q, int from, int to) { for (int i = from; i < to; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w71_0_int(int *p, int *q) { for (int i = 0; i < 71; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w71_3_int(int *p, int *q) { for (int i = 3; i < 71; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w83_0_int(int *p, int *q) { for (int i = 0; i < 83; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w83_3_int(int *p, int *q) { for (int i = 3; i < 83; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w96_0_int(int *p, int *q) { for (int i = 0; i < 96; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void w96_3_int(int *p, int *q) { for (int i = 3; i < 96; i++) p[i] = (int)((unsigned)q[i] * 3u + 1u); }
static void any_i64(i64 *p, i64 *q, int from, int to) { for (int i = from; i < to; i++) p[i] = q[i] + 7; }
static void w37_0_i64(i64 *p, i64 *q) { for (int i = 0; i < 37; i++) p[i] = q[i] + 7; }
static void w37_3_i64(i64 *p, i64 *q) { for (int i = 3; i < 37; i++) p[i] = q[i] + 7; }
static void w40_0_i64(i64 *p, i64 *q) { for (int i = 0; i < 40; i++) p[i] = q[i] + 7; }
static void w40_3_i64(i64 *p, i64 *q) { for (int i = 3; i < 40; i++) p[i] = q[i] + 7; }
static void w43_0_i64(i64 *p, i64 *q) { for (int i = 0; i < 43; i++) p[i] = q[i] + 7; }
static void w43_3_i64(i64 *p, i64 *q) { for (int i = 3; i < 43; i++) p[i] = q[i] + 7; }
static void w53_0_i64(i64 *p, i64 *q) { for (int i = 0; i < 53; i++) p[i] = q[i] + 7; }
static void w53_3_i64(i64 *p, i64 *q) { for (int i = 3; i < 53; i++) p[i] = q[i] + 7; }
static void any_f32(float *p, float *q, int from, int to, float k) { for (int i = from; i < to; i++) p[i] = q[i] * k; }
static void w69_0_f32(float *p, float *q, float k) { for (int i = 0; i < 69; i++) p[i] = q[i] * k; }
static void w69_3_f32(float *p, float *q, float k) { for (int i = 3; i < 69; i++) p[i] = q[i] * k; }
static void w75_0_f32(float *p, float *q, float k) { for (int i = 0; i < 75; i++) p[i] = q[i] * k; }
static void w75_3_f32(float *p, float *q, float k) { for (int i = 3; i < 75; i++) p[i] = q[i] * k; }
static void w88_0_f32(float *p, float *q, float k) { for (int i = 0; i < 88; i++) p[i] = q[i] * k; }
static void w88_3_f32(float *p, float *q, float k) { for (int i = 3; i < 88; i++) p[i] = q[i] * k; }
static void any_f64(double *p, double *q, int from, int to) { for (int i = from; i < to; i++) p[i] = q[i] * 0.75; }
static void w33_0_f64(double *p, double *q) { for (int i = 0; i < 33; i++) p[i] = q[i] * 0.75; }
static void w33_3_f64(double *p, double *q) { for (int i = 3; i < 33; i++) p[i] = q[i] * 0.75; }
static void w40_0_f64(double *p, double *q) { for (int i = 0; i < 40; i++) p[i] = q[i] * 0.75; }
static void w40_3_f64(double *p, double *q) { for (int i = 3; i < 40; i++) p[i] = q[i] * 0.75; }
static void w41_0_f64(double *p, double *q) { for (int i = 0; i < 41; i++) p[i] = q[i] * 0.75; }
static void w41_3_f64(double *p, double *q) { for (int i = 3; i < 41; i++) p[i] = q[i] * 0.75; }
static void w47_0_f64(double *p, double *q) { for (int i = 0; i < 47; i++) p[i] = q[i] * 0.75; }
static void w47_3_f64(double *p, double *q) { for (int i = 3; i < 47; i++) p[i] = q[i] * 0.75; }
static u64 main_u8(void) {
    static u8 room[682]; u64 h = 7;
    for (int at = 0; at < 33; at++) for (int by = 0; by < 12; by++) {
        for (int i = 0; i < 682; i++) room[i] = (u8)((i * 7 + 3) % 251);
        w289_0_u8(room + at + by, room + at); any_u8(room + at, room + at + by, by, 289 - at % 5);
        w289_3_u8(room + at, room + at + by); any_u8(room + at + by, room + at, by, 289 - at % 5);
        w289_0_u8(room + 341, room + at); any_u8(room + at, room + 334 + by, 0, 289);
        w301_0_u8(room + at, room + at + by); any_u8(room + at + by, room + at, by, 301 - at % 5);
        w301_3_u8(room + at + by, room + at); any_u8(room + at, room + at + by, by, 301 - at % 5);
        w301_0_u8(room + 341, room + at); any_u8(room + at, room + 334 + by, 0, 301);
        for (int i = 0; i < 682; i++) h = h * 31 + (u64)(i64)room[i];
    }
    return h;
}
static u64 main_i16(void) {
    static i16 room[402]; u64 h = 7;
    for (int at = 0; at < 17; at++) for (int by = 0; by < 12; by++) {
        for (int i = 0; i < 402; i++) room[i] = (i16)(i * 91 - 7000);
        w147_0_i16(room + at + by, room + at); any_i16(room + at, room + at + by, by, 147 - at % 5);
        w147_3_i16(room + at, room + at + by); any_i16(room + at + by, room + at, by, 147 - at % 5);
        w147_0_i16(room + 201, room + at); any_i16(room + at, room + 194 + by, 0, 147);
        w161_0_i16(room + at, room + at + by); any_i16(room + at + by, room + at, by, 161 - at % 5);
        w161_3_i16(room + at + by, room + at); any_i16(room + at, room + at + by, by, 161 - at % 5);
        w161_0_i16(room + 201, room + at); any_i16(room + at, room + 194 + by, 0, 161);
        for (int i = 0; i < 402; i++) h = h * 31 + (u64)(i64)room[i];
    }
    return h;
}
static u64 main_int(void) {
    static int room[272]; u64 h = 7;
    for (int at = 0; at < 9; at++) for (int by = 0; by < 12; by++) {
        for (int i = 0; i < 272; i++) room[i] = i * 70001 - 9;
        w71_0_int(room + at + by, room + at); any_int(room + at, room + at + by, by, 71 - at % 5);
        w71_3_int(room + at, room + at + by); any_int(room + at + by, room + at, by, 71 - at % 5);
        w71_0_int(room + 136, room + at); any_int(room + at, room + 129 + by, 0, 71);
        w83_0_int(room + at, room + at + by); any_int(room + at + by, room + at, by, 83 - at % 5);
        w83_3_int(room + at + by, room + at); any_int(room + at, room + at + by, by, 83 - at % 5);
        w83_0_int(room + 136, room + at); any_int(room + at, room + 129 + by, 0, 83);
        w96_0_int(room + at + by, room + at); any_int(room + at, room + at + by, by, 96 - at % 5);
        w96_3_int(room + at, room + at + by); any_int(room + at + by, room + at, by, 96 - at % 5);
        w96_0_int(room + 136, room + at); any_int(room + at, room + 129 + by, 0, 96);
        for (int i = 0; i < 272; i++) h = h * 31 + (u64)(i64)room[i];
    }
    return h;
}
static u64 main_i64(void) {
    static i64 room[186]; u64 h = 7;
    for (int at = 0; at < 5; at++) for (int by = 0; by < 9; by++) {
        for (int i = 0; i < 186; i++) room[i] = (i64)i * 5000000011LL;
        w37_0_i64(room + at + by, room + at); any_i64(room + at, room + at + by, by, 37 - at % 5);
        w37_3_i64(room + at, room + at + by); any_i64(room + at + by, room + at, by, 37 - at % 5);
        w37_0_i64(room + 93, room + at); any_i64(room + at, room + 86 + by, 0, 37);
        w40_0_i64(room + at, room + at + by); any_i64(room + at + by, room + at, by, 40 - at % 5);
        w40_3_i64(room + at + by, room + at); any_i64(room + at, room + at + by, by, 40 - at % 5);
        w40_0_i64(room + 93, room + at); any_i64(room + at, room + 86 + by, 0, 40);
        w43_0_i64(room + at + by, room + at); any_i64(room + at, room + at + by, by, 43 - at % 5);
        w43_3_i64(room + at, room + at + by); any_i64(room + at + by, room + at, by, 43 - at % 5);
        w43_0_i64(room + 93, room + at); any_i64(room + at, room + 86 + by, 0, 43);
        w53_0_i64(room + at, room + at + by); any_i64(room + at + by, room + at, by, 53 - at % 5);
        w53_3_i64(room + at + by, room + at); any_i64(room + at, room + at + by, by, 53 - at % 5);
        w53_0_i64(room + 93, room + at); any_i64(room + at, room + 86 + by, 0, 53);
        for (int i = 0; i < 186; i++) h = h * 31 + (u64)(i64)room[i];
    }
    return h;
}
static u64 main_f32(void) {
    static float room[256]; u64 h = 7;
    for (int at = 0; at < 9; at++) for (int by = 0; by < 12; by++) {
        for (int i = 0; i < 256; i++) room[i] = (float)i * 0.5f;
        w69_0_f32(room + at + by, room + at, 0.75f); any_f32(room + at, room + at + by, by, 69 - at % 5, 0.75f);
        w69_3_f32(room + at, room + at + by, 0.75f); any_f32(room + at + by, room + at, by, 69 - at % 5, 0.75f);
        w69_0_f32(room + 128, room + at, 0.75f); any_f32(room + at, room + 121 + by, 0, 69, 0.75f);
        w75_0_f32(room + at, room + at + by, 0.75f); any_f32(room + at + by, room + at, by, 75 - at % 5, 0.75f);
        w75_3_f32(room + at + by, room + at, 0.75f); any_f32(room + at, room + at + by, by, 75 - at % 5, 0.75f);
        w75_0_f32(room + 128, room + at, 0.75f); any_f32(room + at, room + 121 + by, 0, 75, 0.75f);
        w88_0_f32(room + at + by, room + at, 0.75f); any_f32(room + at, room + at + by, by, 88 - at % 5, 0.75f);
        w88_3_f32(room + at, room + at + by, 0.75f); any_f32(room + at + by, room + at, by, 88 - at % 5, 0.75f);
        w88_0_f32(room + 128, room + at, 0.75f); any_f32(room + at, room + 121 + by, 0, 88, 0.75f);
        for (int i = 0; i < 256; i++) h = h * 31 + (u64)(i64)((double)room[i] * 4096.0);
    }
    return h;
}
static u64 main_f64(void) {
    static double room[174]; u64 h = 7;
    for (int at = 0; at < 5; at++) for (int by = 0; by < 9; by++) {
        for (int i = 0; i < 174; i++) room[i] = (double)i * 0.5;
        w33_0_f64(room + at + by, room + at); any_f64(room + at, room + at + by, by, 33 - at % 5);
        w33_3_f64(room + at, room + at + by); any_f64(room + at + by, room + at, by, 33 - at % 5);
        w33_0_f64(room + 87, room + at); any_f64(room + at, room + 80 + by, 0, 33);
        w40_0_f64(room + at, room + at + by); any_f64(room + at + by, room + at, by, 40 - at % 5);
        w40_3_f64(room + at + by, room + at); any_f64(room + at, room + at + by, by, 40 - at % 5);
        w40_0_f64(room + 87, room + at); any_f64(room + at, room + 80 + by, 0, 40);
        w41_0_f64(room + at + by, room + at); any_f64(room + at, room + at + by, by, 41 - at % 5);
        w41_3_f64(room + at, room + at + by); any_f64(room + at + by, room + at, by, 41 - at % 5);
        w41_0_f64(room + 87, room + at); any_f64(room + at, room + 80 + by, 0, 41);
        w47_0_f64(room + at, room + at + by); any_f64(room + at + by, room + at, by, 47 - at % 5);
        w47_3_f64(room + at + by, room + at); any_f64(room + at, room + at + by, by, 47 - at % 5);
        w47_0_f64(room + 87, room + at); any_f64(room + at, room + 80 + by, 0, 47);
        for (int i = 0; i < 174; i++) h = h * 31 + (u64)(i64)(room[i] * 4096.0);
    }
    return h;
}
int main(void) {
    printf("u8 %llu\n", main_u8());
    printf("i16 %llu\n", main_i16());
    printf("int %llu\n", main_int());
    printf("i64 %llu\n", main_i64());
    printf("f32 %llu\n", main_f32());
    printf("f64 %llu\n", main_f64());
    return 0;
}
