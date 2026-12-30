// Loops that read what they wrote a fixed number of elements before.
#include <stdio.h>
#include <stdlib.h>

static void masked_int_2(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 2]) & 65535; }
}
static void masked_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 3]) & 65535; }
}
static void masked_int_4(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 4]) & 65535; }
}
static void masked_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 5]) & 65535; }
}
static void masked_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 6]) & 65535; }
}
static void masked_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 7]) & 65535; }
}
static void masked_int_8(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 8]) & 65535; }
}
static void masked_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 9]) & 65535; }
}
static void masked_int_10(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 10]) & 65535; }
}
static void masked_int_11(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 11]) & 65535; }
}
static void masked_int_12(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 12]) & 65535; }
}
static void masked_int_13(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 13]) & 65535; }
}
static void masked_int_14(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 14]) & 65535; }
}
static void masked_int_15(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 15]) & 65535; }
}
static void added_int_2(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 2]; }
}
static void added_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 3]; }
}
static void added_int_4(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 4]; }
}
static void added_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 5]; }
}
static void added_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 6]; }
}
static void added_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 7]; }
}
static void added_int_8(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 8]; }
}
static void added_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 9]; }
}
static void added_int_10(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 10]; }
}
static void added_int_11(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 11]; }
}
static void added_int_12(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 12]; }
}
static void added_int_13(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 13]; }
}
static void added_int_14(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 14]; }
}
static void added_int_15(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 15]; }
}
static void other_int_2(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 2]) & 1023; }
}
static void other_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 3]) & 1023; }
}
static void other_int_4(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 4]) & 1023; }
}
static void other_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 5]) & 1023; }
}
static void other_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 6]) & 1023; }
}
static void other_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 7]) & 1023; }
}
static void other_int_8(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 8]) & 1023; }
}
static void other_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 9]) & 1023; }
}
static void other_int_10(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 10]) & 1023; }
}
static void other_int_11(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 11]) & 1023; }
}
static void other_int_12(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 12]) & 1023; }
}
static void other_int_13(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 13]) & 1023; }
}
static void other_int_14(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 14]) & 1023; }
}
static void other_int_15(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (a[i] - c[i - 15]) & 1023; }
}
static void twice_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = ((c[i - 3] ^ a[i]) + c[i - 3] * 3) & 255; }
}
static void twice_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = ((c[i - 5] ^ a[i]) + c[i - 5] * 3) & 255; }
}
static void twice_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = ((c[i - 6] ^ a[i]) + c[i - 6] * 3) & 255; }
}
static void twice_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = ((c[i - 7] ^ a[i]) + c[i - 7] * 3) & 255; }
}
static void twice_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = ((c[i - 9] ^ a[i]) + c[i - 9] * 3) & 255; }
}
static void greatest_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3] > a[i] ? c[i - 3] : a[i]; }
}
static void greatest_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5] > a[i] ? c[i - 5] : a[i]; }
}
static void greatest_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6] > a[i] ? c[i - 6] : a[i]; }
}
static void greatest_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7] > a[i] ? c[i - 7] : a[i]; }
}
static void greatest_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9] > a[i] ? c[i - 9] : a[i]; }
}
static void odd_mask_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 3] + a[i]) & 1021; }
}
static void odd_mask_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 5] + a[i]) & 1021; }
}
static void odd_mask_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 6] + a[i]) & 1021; }
}
static void odd_mask_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 7] + a[i]) & 1021; }
}
static void odd_mask_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 9] + a[i]) & 1021; }
}
static void moved_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 3] >> 1) + a[i]; }
}
static void moved_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 5] >> 1) + a[i]; }
}
static void moved_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 6] >> 1) + a[i]; }
}
static void moved_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 7] >> 1) + a[i]; }
}
static void moved_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i - 9] >> 1) + a[i]; }
}
static void copied_int_3(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3]; }
}
static void copied_int_5(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5]; }
}
static void copied_int_6(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6]; }
}
static void copied_int_7(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7]; }
}
static void copied_int_9(int *c, int *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9]; }
}
static void masked_u32_3(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 3]) & 65535; }
}
static void masked_u32_5(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 5]) & 65535; }
}
static void masked_u32_6(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 6]) & 65535; }
}
static void masked_u32_7(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 7]) & 65535; }
}
static void masked_u32_9(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = (c[i] + c[i - 9]) & 65535; }
}
static void added_u32_3(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 3]; }
}
static void added_u32_5(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 5]; }
}
static void added_u32_6(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 6]; }
}
static void added_u32_7(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 7]; }
}
static void added_u32_9(unsigned *c, unsigned *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 9]; }
}
static void added_i64_3(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 3]; }
}
static void added_i64_5(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 5]; }
}
static void added_i64_6(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 6]; }
}
static void added_i64_7(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 7]; }
}
static void added_i64_9(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 9]; }
}
static void copied_i64_3(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3]; }
}
static void copied_i64_5(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5]; }
}
static void copied_i64_6(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6]; }
}
static void copied_i64_7(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7]; }
}
static void copied_i64_9(long long *c, long long *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9]; }
}
static void added_f32_3(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 3]; }
}
static void added_f32_5(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 5]; }
}
static void added_f32_6(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 6]; }
}
static void added_f32_7(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 7]; }
}
static void added_f32_9(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 9]; }
}
static void copied_f32_3(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3]; }
}
static void copied_f32_5(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5]; }
}
static void copied_f32_6(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6]; }
}
static void copied_f32_7(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7]; }
}
static void copied_f32_9(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9]; }
}
static void halved_f32_3(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3] * 0.5f + a[i]; }
}
static void halved_f32_5(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5] * 0.5f + a[i]; }
}
static void halved_f32_6(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6] * 0.5f + a[i]; }
}
static void halved_f32_7(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7] * 0.5f + a[i]; }
}
static void halved_f32_9(float *c, float *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9] * 0.5f + a[i]; }
}
static void added_float_2(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 2]; }
}
static void added_float_3(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 3]; }
}
static void added_float_4(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 4]; }
}
static void added_float_5(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 5]; }
}
static void added_float_6(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 6]; }
}
static void added_float_7(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 7]; }
}
static void added_float_8(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 8]; }
}
static void added_float_9(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 9]; }
}
static void added_float_10(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 10]; }
}
static void added_float_11(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 11]; }
}
static void added_float_12(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 12]; }
}
static void added_float_13(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 13]; }
}
static void added_float_14(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 14]; }
}
static void added_float_15(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i] + c[i - 15]; }
}
static void copied_float_3(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3]; }
}
static void copied_float_5(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5]; }
}
static void copied_float_6(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6]; }
}
static void copied_float_7(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7]; }
}
static void copied_float_9(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9]; }
}
static void halved_float_3(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 3] * 0.5 + a[i]; }
}
static void halved_float_5(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 5] * 0.5 + a[i]; }
}
static void halved_float_6(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 6] * 0.5 + a[i]; }
}
static void halved_float_7(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 7] * 0.5 + a[i]; }
}
static void halved_float_9(double *c, double *a, int from, int n) {
    for (int i = from; i < n; i++) { c[i] = c[i - 9] * 0.5 + a[i]; }
}
static int in_list(int *c, int n) {
    int s = 0;
    for (int i = 5; i < n; i++) { c[i] = (c[i] + c[i - 5]) & 65535; s += c[i]; }
    return s;
}
static unsigned check_int(int *c, int n) {
    unsigned h = 7;
    for (int i = 0; i < n; i++) { h = h * 31 + (unsigned)((long long)c[i] & 1048575); }
    return h;
}
static unsigned check_u32(unsigned *c, int n) {
    unsigned h = 7;
    for (int i = 0; i < n; i++) { h = h * 31 + (unsigned)((long long)c[i] & 1048575); }
    return h;
}
static unsigned check_i64(long long *c, int n) {
    unsigned h = 7;
    for (int i = 0; i < n; i++) { h = h * 31 + (unsigned)((long long)c[i] & 1048575); }
    return h;
}
static unsigned check_f32(float *c, int n) {
    unsigned h = 7;
    for (int i = 0; i < n; i++) { h = h * 31 + (unsigned)((long long)c[i] & 1048575); }
    return h;
}
static unsigned check_float(double *c, int n) {
    unsigned h = 7;
    for (int i = 0; i < n; i++) { h = h * 31 + (unsigned)((long long)c[i] & 1048575); }
    return h;
}
int main(void) {
    int sizes[9] = {15, 16, 19, 22, 24, 33, 47, 100, 203};
    static int c_int[210], a_int[210];
    static unsigned c_u32[210], a_u32[210];
    static long long c_i64[210], a_i64[210];
    static float c_f32[210], a_f32[210];
    static double c_float[210], a_float[210];
    for (int t = 0; t < 9; t++) {
        int n = sizes[t];
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_2(&c_int[0], &a_int[0], 2, n);
        masked_int_2(&c_int[1], &a_int[0], 2, n - 3);
        printf("masked_int_2 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_3(&c_int[0], &a_int[0], 3, n);
        masked_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("masked_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_4(&c_int[0], &a_int[0], 4, n);
        masked_int_4(&c_int[1], &a_int[0], 4, n - 3);
        printf("masked_int_4 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_5(&c_int[0], &a_int[0], 5, n);
        masked_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("masked_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_6(&c_int[0], &a_int[0], 6, n);
        masked_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("masked_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_7(&c_int[0], &a_int[0], 7, n);
        masked_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("masked_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_8(&c_int[0], &a_int[0], 8, n);
        masked_int_8(&c_int[1], &a_int[0], 8, n - 3);
        printf("masked_int_8 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_9(&c_int[0], &a_int[0], 9, n);
        masked_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("masked_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_10(&c_int[0], &a_int[0], 10, n);
        masked_int_10(&c_int[1], &a_int[0], 10, n - 3);
        printf("masked_int_10 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_11(&c_int[0], &a_int[0], 11, n);
        masked_int_11(&c_int[1], &a_int[0], 11, n - 3);
        printf("masked_int_11 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_12(&c_int[0], &a_int[0], 12, n);
        masked_int_12(&c_int[1], &a_int[0], 12, n - 3);
        printf("masked_int_12 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_13(&c_int[0], &a_int[0], 13, n);
        masked_int_13(&c_int[1], &a_int[0], 13, n - 3);
        printf("masked_int_13 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_14(&c_int[0], &a_int[0], 14, n);
        masked_int_14(&c_int[1], &a_int[0], 14, n - 3);
        printf("masked_int_14 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        masked_int_15(&c_int[0], &a_int[0], 15, n);
        masked_int_15(&c_int[1], &a_int[0], 15, n - 3);
        printf("masked_int_15 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_2(&c_int[0], &a_int[0], 2, n);
        added_int_2(&c_int[1], &a_int[0], 2, n - 3);
        printf("added_int_2 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_3(&c_int[0], &a_int[0], 3, n);
        added_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("added_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_4(&c_int[0], &a_int[0], 4, n);
        added_int_4(&c_int[1], &a_int[0], 4, n - 3);
        printf("added_int_4 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_5(&c_int[0], &a_int[0], 5, n);
        added_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("added_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_6(&c_int[0], &a_int[0], 6, n);
        added_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("added_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_7(&c_int[0], &a_int[0], 7, n);
        added_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("added_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_8(&c_int[0], &a_int[0], 8, n);
        added_int_8(&c_int[1], &a_int[0], 8, n - 3);
        printf("added_int_8 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_9(&c_int[0], &a_int[0], 9, n);
        added_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("added_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_10(&c_int[0], &a_int[0], 10, n);
        added_int_10(&c_int[1], &a_int[0], 10, n - 3);
        printf("added_int_10 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_11(&c_int[0], &a_int[0], 11, n);
        added_int_11(&c_int[1], &a_int[0], 11, n - 3);
        printf("added_int_11 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_12(&c_int[0], &a_int[0], 12, n);
        added_int_12(&c_int[1], &a_int[0], 12, n - 3);
        printf("added_int_12 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_13(&c_int[0], &a_int[0], 13, n);
        added_int_13(&c_int[1], &a_int[0], 13, n - 3);
        printf("added_int_13 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_14(&c_int[0], &a_int[0], 14, n);
        added_int_14(&c_int[1], &a_int[0], 14, n - 3);
        printf("added_int_14 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        added_int_15(&c_int[0], &a_int[0], 15, n);
        added_int_15(&c_int[1], &a_int[0], 15, n - 3);
        printf("added_int_15 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_2(&c_int[0], &a_int[0], 2, n);
        other_int_2(&c_int[1], &a_int[0], 2, n - 3);
        printf("other_int_2 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_3(&c_int[0], &a_int[0], 3, n);
        other_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("other_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_4(&c_int[0], &a_int[0], 4, n);
        other_int_4(&c_int[1], &a_int[0], 4, n - 3);
        printf("other_int_4 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_5(&c_int[0], &a_int[0], 5, n);
        other_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("other_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_6(&c_int[0], &a_int[0], 6, n);
        other_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("other_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_7(&c_int[0], &a_int[0], 7, n);
        other_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("other_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_8(&c_int[0], &a_int[0], 8, n);
        other_int_8(&c_int[1], &a_int[0], 8, n - 3);
        printf("other_int_8 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_9(&c_int[0], &a_int[0], 9, n);
        other_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("other_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_10(&c_int[0], &a_int[0], 10, n);
        other_int_10(&c_int[1], &a_int[0], 10, n - 3);
        printf("other_int_10 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_11(&c_int[0], &a_int[0], 11, n);
        other_int_11(&c_int[1], &a_int[0], 11, n - 3);
        printf("other_int_11 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_12(&c_int[0], &a_int[0], 12, n);
        other_int_12(&c_int[1], &a_int[0], 12, n - 3);
        printf("other_int_12 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_13(&c_int[0], &a_int[0], 13, n);
        other_int_13(&c_int[1], &a_int[0], 13, n - 3);
        printf("other_int_13 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_14(&c_int[0], &a_int[0], 14, n);
        other_int_14(&c_int[1], &a_int[0], 14, n - 3);
        printf("other_int_14 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        other_int_15(&c_int[0], &a_int[0], 15, n);
        other_int_15(&c_int[1], &a_int[0], 15, n - 3);
        printf("other_int_15 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        twice_int_3(&c_int[0], &a_int[0], 3, n);
        twice_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("twice_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        twice_int_5(&c_int[0], &a_int[0], 5, n);
        twice_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("twice_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        twice_int_6(&c_int[0], &a_int[0], 6, n);
        twice_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("twice_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        twice_int_7(&c_int[0], &a_int[0], 7, n);
        twice_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("twice_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        twice_int_9(&c_int[0], &a_int[0], 9, n);
        twice_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("twice_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        greatest_int_3(&c_int[0], &a_int[0], 3, n);
        greatest_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("greatest_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        greatest_int_5(&c_int[0], &a_int[0], 5, n);
        greatest_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("greatest_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        greatest_int_6(&c_int[0], &a_int[0], 6, n);
        greatest_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("greatest_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        greatest_int_7(&c_int[0], &a_int[0], 7, n);
        greatest_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("greatest_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        greatest_int_9(&c_int[0], &a_int[0], 9, n);
        greatest_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("greatest_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        odd_mask_int_3(&c_int[0], &a_int[0], 3, n);
        odd_mask_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("odd_mask_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        odd_mask_int_5(&c_int[0], &a_int[0], 5, n);
        odd_mask_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("odd_mask_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        odd_mask_int_6(&c_int[0], &a_int[0], 6, n);
        odd_mask_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("odd_mask_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        odd_mask_int_7(&c_int[0], &a_int[0], 7, n);
        odd_mask_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("odd_mask_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        odd_mask_int_9(&c_int[0], &a_int[0], 9, n);
        odd_mask_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("odd_mask_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        moved_int_3(&c_int[0], &a_int[0], 3, n);
        moved_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("moved_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        moved_int_5(&c_int[0], &a_int[0], 5, n);
        moved_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("moved_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        moved_int_6(&c_int[0], &a_int[0], 6, n);
        moved_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("moved_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        moved_int_7(&c_int[0], &a_int[0], 7, n);
        moved_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("moved_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        moved_int_9(&c_int[0], &a_int[0], 9, n);
        moved_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("moved_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        copied_int_3(&c_int[0], &a_int[0], 3, n);
        copied_int_3(&c_int[1], &a_int[0], 3, n - 3);
        printf("copied_int_3 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        copied_int_5(&c_int[0], &a_int[0], 5, n);
        copied_int_5(&c_int[1], &a_int[0], 5, n - 3);
        printf("copied_int_5 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        copied_int_6(&c_int[0], &a_int[0], 6, n);
        copied_int_6(&c_int[1], &a_int[0], 6, n - 3);
        printf("copied_int_6 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        copied_int_7(&c_int[0], &a_int[0], 7, n);
        copied_int_7(&c_int[1], &a_int[0], 7, n - 3);
        printf("copied_int_7 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_int[i] = (i * 7 + t) % 13; a_int[i] = (i * 5 + 3) % 11; }
        copied_int_9(&c_int[0], &a_int[0], 9, n);
        copied_int_9(&c_int[1], &a_int[0], 9, n - 3);
        printf("copied_int_9 %d %u\n", n, check_int(&c_int[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        masked_u32_3(&c_u32[0], &a_u32[0], 3, n);
        masked_u32_3(&c_u32[1], &a_u32[0], 3, n - 3);
        printf("masked_u32_3 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        masked_u32_5(&c_u32[0], &a_u32[0], 5, n);
        masked_u32_5(&c_u32[1], &a_u32[0], 5, n - 3);
        printf("masked_u32_5 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        masked_u32_6(&c_u32[0], &a_u32[0], 6, n);
        masked_u32_6(&c_u32[1], &a_u32[0], 6, n - 3);
        printf("masked_u32_6 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        masked_u32_7(&c_u32[0], &a_u32[0], 7, n);
        masked_u32_7(&c_u32[1], &a_u32[0], 7, n - 3);
        printf("masked_u32_7 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        masked_u32_9(&c_u32[0], &a_u32[0], 9, n);
        masked_u32_9(&c_u32[1], &a_u32[0], 9, n - 3);
        printf("masked_u32_9 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        added_u32_3(&c_u32[0], &a_u32[0], 3, n);
        added_u32_3(&c_u32[1], &a_u32[0], 3, n - 3);
        printf("added_u32_3 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        added_u32_5(&c_u32[0], &a_u32[0], 5, n);
        added_u32_5(&c_u32[1], &a_u32[0], 5, n - 3);
        printf("added_u32_5 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        added_u32_6(&c_u32[0], &a_u32[0], 6, n);
        added_u32_6(&c_u32[1], &a_u32[0], 6, n - 3);
        printf("added_u32_6 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        added_u32_7(&c_u32[0], &a_u32[0], 7, n);
        added_u32_7(&c_u32[1], &a_u32[0], 7, n - 3);
        printf("added_u32_7 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_u32[i] = (i * 7 + t) % 13; a_u32[i] = (i * 5 + 3) % 11; }
        added_u32_9(&c_u32[0], &a_u32[0], 9, n);
        added_u32_9(&c_u32[1], &a_u32[0], 9, n - 3);
        printf("added_u32_9 %d %u\n", n, check_u32(&c_u32[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        added_i64_3(&c_i64[0], &a_i64[0], 3, n);
        added_i64_3(&c_i64[1], &a_i64[0], 3, n - 3);
        printf("added_i64_3 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        added_i64_5(&c_i64[0], &a_i64[0], 5, n);
        added_i64_5(&c_i64[1], &a_i64[0], 5, n - 3);
        printf("added_i64_5 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        added_i64_6(&c_i64[0], &a_i64[0], 6, n);
        added_i64_6(&c_i64[1], &a_i64[0], 6, n - 3);
        printf("added_i64_6 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        added_i64_7(&c_i64[0], &a_i64[0], 7, n);
        added_i64_7(&c_i64[1], &a_i64[0], 7, n - 3);
        printf("added_i64_7 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        added_i64_9(&c_i64[0], &a_i64[0], 9, n);
        added_i64_9(&c_i64[1], &a_i64[0], 9, n - 3);
        printf("added_i64_9 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        copied_i64_3(&c_i64[0], &a_i64[0], 3, n);
        copied_i64_3(&c_i64[1], &a_i64[0], 3, n - 3);
        printf("copied_i64_3 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        copied_i64_5(&c_i64[0], &a_i64[0], 5, n);
        copied_i64_5(&c_i64[1], &a_i64[0], 5, n - 3);
        printf("copied_i64_5 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        copied_i64_6(&c_i64[0], &a_i64[0], 6, n);
        copied_i64_6(&c_i64[1], &a_i64[0], 6, n - 3);
        printf("copied_i64_6 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        copied_i64_7(&c_i64[0], &a_i64[0], 7, n);
        copied_i64_7(&c_i64[1], &a_i64[0], 7, n - 3);
        printf("copied_i64_7 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_i64[i] = (i * 7 + t) % 13; a_i64[i] = (i * 5 + 3) % 11; }
        copied_i64_9(&c_i64[0], &a_i64[0], 9, n);
        copied_i64_9(&c_i64[1], &a_i64[0], 9, n - 3);
        printf("copied_i64_9 %d %u\n", n, check_i64(&c_i64[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        added_f32_3(&c_f32[0], &a_f32[0], 3, n);
        added_f32_3(&c_f32[1], &a_f32[0], 3, n - 3);
        printf("added_f32_3 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        added_f32_5(&c_f32[0], &a_f32[0], 5, n);
        added_f32_5(&c_f32[1], &a_f32[0], 5, n - 3);
        printf("added_f32_5 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        added_f32_6(&c_f32[0], &a_f32[0], 6, n);
        added_f32_6(&c_f32[1], &a_f32[0], 6, n - 3);
        printf("added_f32_6 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        added_f32_7(&c_f32[0], &a_f32[0], 7, n);
        added_f32_7(&c_f32[1], &a_f32[0], 7, n - 3);
        printf("added_f32_7 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        added_f32_9(&c_f32[0], &a_f32[0], 9, n);
        added_f32_9(&c_f32[1], &a_f32[0], 9, n - 3);
        printf("added_f32_9 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        copied_f32_3(&c_f32[0], &a_f32[0], 3, n);
        copied_f32_3(&c_f32[1], &a_f32[0], 3, n - 3);
        printf("copied_f32_3 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        copied_f32_5(&c_f32[0], &a_f32[0], 5, n);
        copied_f32_5(&c_f32[1], &a_f32[0], 5, n - 3);
        printf("copied_f32_5 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        copied_f32_6(&c_f32[0], &a_f32[0], 6, n);
        copied_f32_6(&c_f32[1], &a_f32[0], 6, n - 3);
        printf("copied_f32_6 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        copied_f32_7(&c_f32[0], &a_f32[0], 7, n);
        copied_f32_7(&c_f32[1], &a_f32[0], 7, n - 3);
        printf("copied_f32_7 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        copied_f32_9(&c_f32[0], &a_f32[0], 9, n);
        copied_f32_9(&c_f32[1], &a_f32[0], 9, n - 3);
        printf("copied_f32_9 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        halved_f32_3(&c_f32[0], &a_f32[0], 3, n);
        halved_f32_3(&c_f32[1], &a_f32[0], 3, n - 3);
        printf("halved_f32_3 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        halved_f32_5(&c_f32[0], &a_f32[0], 5, n);
        halved_f32_5(&c_f32[1], &a_f32[0], 5, n - 3);
        printf("halved_f32_5 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        halved_f32_6(&c_f32[0], &a_f32[0], 6, n);
        halved_f32_6(&c_f32[1], &a_f32[0], 6, n - 3);
        printf("halved_f32_6 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        halved_f32_7(&c_f32[0], &a_f32[0], 7, n);
        halved_f32_7(&c_f32[1], &a_f32[0], 7, n - 3);
        printf("halved_f32_7 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_f32[i] = (i * 7 + t) % 13; a_f32[i] = (i * 5 + 3) % 11; }
        halved_f32_9(&c_f32[0], &a_f32[0], 9, n);
        halved_f32_9(&c_f32[1], &a_f32[0], 9, n - 3);
        printf("halved_f32_9 %d %u\n", n, check_f32(&c_f32[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_2(&c_float[0], &a_float[0], 2, n);
        added_float_2(&c_float[1], &a_float[0], 2, n - 3);
        printf("added_float_2 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_3(&c_float[0], &a_float[0], 3, n);
        added_float_3(&c_float[1], &a_float[0], 3, n - 3);
        printf("added_float_3 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_4(&c_float[0], &a_float[0], 4, n);
        added_float_4(&c_float[1], &a_float[0], 4, n - 3);
        printf("added_float_4 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_5(&c_float[0], &a_float[0], 5, n);
        added_float_5(&c_float[1], &a_float[0], 5, n - 3);
        printf("added_float_5 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_6(&c_float[0], &a_float[0], 6, n);
        added_float_6(&c_float[1], &a_float[0], 6, n - 3);
        printf("added_float_6 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_7(&c_float[0], &a_float[0], 7, n);
        added_float_7(&c_float[1], &a_float[0], 7, n - 3);
        printf("added_float_7 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_8(&c_float[0], &a_float[0], 8, n);
        added_float_8(&c_float[1], &a_float[0], 8, n - 3);
        printf("added_float_8 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_9(&c_float[0], &a_float[0], 9, n);
        added_float_9(&c_float[1], &a_float[0], 9, n - 3);
        printf("added_float_9 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_10(&c_float[0], &a_float[0], 10, n);
        added_float_10(&c_float[1], &a_float[0], 10, n - 3);
        printf("added_float_10 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_11(&c_float[0], &a_float[0], 11, n);
        added_float_11(&c_float[1], &a_float[0], 11, n - 3);
        printf("added_float_11 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_12(&c_float[0], &a_float[0], 12, n);
        added_float_12(&c_float[1], &a_float[0], 12, n - 3);
        printf("added_float_12 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_13(&c_float[0], &a_float[0], 13, n);
        added_float_13(&c_float[1], &a_float[0], 13, n - 3);
        printf("added_float_13 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_14(&c_float[0], &a_float[0], 14, n);
        added_float_14(&c_float[1], &a_float[0], 14, n - 3);
        printf("added_float_14 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        added_float_15(&c_float[0], &a_float[0], 15, n);
        added_float_15(&c_float[1], &a_float[0], 15, n - 3);
        printf("added_float_15 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        copied_float_3(&c_float[0], &a_float[0], 3, n);
        copied_float_3(&c_float[1], &a_float[0], 3, n - 3);
        printf("copied_float_3 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        copied_float_5(&c_float[0], &a_float[0], 5, n);
        copied_float_5(&c_float[1], &a_float[0], 5, n - 3);
        printf("copied_float_5 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        copied_float_6(&c_float[0], &a_float[0], 6, n);
        copied_float_6(&c_float[1], &a_float[0], 6, n - 3);
        printf("copied_float_6 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        copied_float_7(&c_float[0], &a_float[0], 7, n);
        copied_float_7(&c_float[1], &a_float[0], 7, n - 3);
        printf("copied_float_7 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        copied_float_9(&c_float[0], &a_float[0], 9, n);
        copied_float_9(&c_float[1], &a_float[0], 9, n - 3);
        printf("copied_float_9 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        halved_float_3(&c_float[0], &a_float[0], 3, n);
        halved_float_3(&c_float[1], &a_float[0], 3, n - 3);
        printf("halved_float_3 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        halved_float_5(&c_float[0], &a_float[0], 5, n);
        halved_float_5(&c_float[1], &a_float[0], 5, n - 3);
        printf("halved_float_5 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        halved_float_6(&c_float[0], &a_float[0], 6, n);
        halved_float_6(&c_float[1], &a_float[0], 6, n - 3);
        printf("halved_float_6 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        halved_float_7(&c_float[0], &a_float[0], 7, n);
        halved_float_7(&c_float[1], &a_float[0], 7, n - 3);
        printf("halved_float_7 %d %u\n", n, check_float(&c_float[0], 210));
        for (int i = 0; i < 210; i++) { c_float[i] = (i * 7 + t) % 13; a_float[i] = (i * 5 + 3) % 11; }
        halved_float_9(&c_float[0], &a_float[0], 9, n);
        halved_float_9(&c_float[1], &a_float[0], 9, n - 3);
        printf("halved_float_9 %d %u\n", n, check_float(&c_float[0], 210));
        int l[210];
        for (int i = 0; i < n; i++) { l[i] = (i * 7 + t) % 13; }
        int total = in_list(l, n);
        printf("list %d %d %d\n", n, total, l[n - 1]);
    }
    return 0;
}
