#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define MIN(a, b) ((a) < (b) ? (a) : (b))
static void add_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] + b[i]); }
static void sub_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] - b[i]); }
static void mul_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] * b[i]); }
static void mix_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] * 3 + b[i] * 5); }
static void mean_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] + b[i] + 1) >> 1); }
static void half_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] + b[i]) >> 1); }
static void gray_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] * 77 + b[i] * 179) >> 8); }
static void bits_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] & b[i]) | (a[i] ^ k)); }
static void inv_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(~a[i]); }
static void neg_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(-a[i]); }
static void left_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] << 1); }
static void right_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] >> 2); }
static void right7_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] + b[i]) >> 7); }
static void most_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > b[i] ? a[i] : b[i]); }
static void least_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] < b[i] ? a[i] : b[i]); }
static void most2_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(b[i] <= a[i] ? a[i] : b[i]); }
static void least2_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(b[i] > a[i] ? a[i] : b[i]); }
static void above_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > k ? a[i] : 0); }
static void nabove_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > k ? 0 : a[i]); }
static void same_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] == b[i] ? 1 : 0); }
static void other_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] != k ? a[i] : b[i]); }
static void dist_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > b[i] ? a[i] - b[i] : b[i] - a[i]); }
static void both_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > b[i] && a[i] < k || b[i] == 3 ? a[i] : b[i]); }
static void prod_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] * b[i]) >> 4); }
static void fill_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(k); }
static void zero_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(0); }
static void square_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] + b[i]) * (a[i] - b[i])); }
static void far_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] > 300 ? a[i] : b[i]); }
static void below0_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] < 0 ? 0 : a[i]); }
static void nest_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(((uint8_t)(a[i] + b[i])) * 2 + 1); }
static void nest2_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(((int8_t)(a[i] - b[i])) >> 1); }
static void sat_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] + b[i] > 255 ? 255 : a[i] + b[i]); }
static void sat2_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] + b[i] > 65535 ? 65535 : a[i] + b[i]); }
static void floor0_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] - b[i] < 0 ? 0 : a[i] - b[i]); }
static void three_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] + b[i] + k) >> 2); }
static void onto_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(c[i] + a[i]); }
static void masked_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] & 15) * 16 + (b[i] & 15)); }
static void flag_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] > b[i])); }
static void big_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] * 1000 + b[i]); }
static void ge_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(a[i] >= k ? a[i] : b[i]); }
static void notk_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)(!(a[i] > k) ? a[i] : b[i]); }
static void mean4_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) c[i] = (uint8_t)((a[i] * 2 + b[i] + k + 2) >> 2); }
static void clamp_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { int x = a[i] * 3 - b[i]; if (x < 0) x = 0; if (x > 200) x = 200; c[i] = (uint8_t)x; } }
static void narrow_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { uint8_t x = (uint8_t)(a[i] + b[i]); if (x > k) x = (uint8_t)(x - 7); else x = b[i]; c[i] = x; } }
static void two_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { int x = a[i] + b[i]; c[i] = (uint8_t)(x >> 1); b[i] = (uint8_t)x; } }
static void place_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { a[i] = (uint8_t)(a[i] + k); } }
static void ahead_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { c[i] = (uint8_t)(c[i + 1] + a[i]); } }
static void behind_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k) { for (int i = from; i < to; i++) { c[i + 1] = (uint8_t)(c[i] + a[i]); } }
static int fsum_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; } return s * 7 + t * 3 + u; }
static int fdot_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] * b[i]; } return s * 7 + t * 3 + u; }
static int fdist_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; s += d < 0 ? -d : d; } return s * 7 + t * 3 + u; }
static int fdiff_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] - b[i]; } return s * 7 + t * 3 + u; }
static int fmix_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] + b[i] * 3; } return s * 7 + t * 3 + u; }
static int fless_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s -= a[i]; } return s * 7 + t * 3 + u; }
static int fsq_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += (a[i] - b[i]) * (a[i] - b[i]); } return s * 7 + t * 3 + u; }
static int fabove_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fleast_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] >= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fatmost_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] <= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feq_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] == b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fne_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] != b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fbetween_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k && b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feither_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k || b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fsome_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i]; } } return s * 7 + t * 3 + u; }
static int fsomed_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i] - b[i]; } } return s * 7 + t * 3 + u; }
static int ftwos_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > b[i]) { s += 2; } } return s * 7 + t * 3 + u; }
static int fmax_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmax2_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (s < a[i]) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmin_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmaxd_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; if (d > s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmind_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] + b[i]; if (d < s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmaxc_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MAX(s, a[i]); } return s * 7 + t * 3 + u; }
static int fminc_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MIN(s, a[i]); } return s * 7 + t * 3 + u; }
static int fthree_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; if (a[i] > k) { t += 1; } if (a[i] > u) { u = a[i]; } } return s * 7 + t * 3 + u; }
static int fwrite_u8(uint8_t *c, uint8_t *a, uint8_t *b, int from, int to, uint8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; c[i] = a[i]; if (b[i] < t) { t = b[i]; } } return s * 7 + t * 3 + u; }
static void over_u8(uint8_t *p, uint8_t *q, int n) { for (int i = 0; i < n; i++) p[i] = (uint8_t)(q[i] * 3 + 1); }
static void add_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] + b[i]); }
static void sub_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] - b[i]); }
static void mul_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] * b[i]); }
static void mix_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] * 3 + b[i] * 5); }
static void mean_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] + b[i] + 1) >> 1); }
static void half_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] + b[i]) >> 1); }
static void gray_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] * 77 + b[i] * 179) >> 8); }
static void bits_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] & b[i]) | (a[i] ^ k)); }
static void inv_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(~a[i]); }
static void neg_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(-a[i]); }
static void left_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] << 1); }
static void right_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] >> 2); }
static void right7_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] + b[i]) >> 7); }
static void most_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > b[i] ? a[i] : b[i]); }
static void least_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] < b[i] ? a[i] : b[i]); }
static void most2_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(b[i] <= a[i] ? a[i] : b[i]); }
static void least2_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(b[i] > a[i] ? a[i] : b[i]); }
static void above_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > k ? a[i] : 0); }
static void nabove_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > k ? 0 : a[i]); }
static void same_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] == b[i] ? 1 : 0); }
static void other_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] != k ? a[i] : b[i]); }
static void dist_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > b[i] ? a[i] - b[i] : b[i] - a[i]); }
static void both_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > b[i] && a[i] < k || b[i] == 3 ? a[i] : b[i]); }
static void prod_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] * b[i]) >> 4); }
static void fill_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(k); }
static void zero_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(0); }
static void square_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] + b[i]) * (a[i] - b[i])); }
static void far_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] > 300 ? a[i] : b[i]); }
static void below0_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] < 0 ? 0 : a[i]); }
static void nest_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(((uint8_t)(a[i] + b[i])) * 2 + 1); }
static void nest2_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(((int8_t)(a[i] - b[i])) >> 1); }
static void sat_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] + b[i] > 255 ? 255 : a[i] + b[i]); }
static void sat2_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] + b[i] > 65535 ? 65535 : a[i] + b[i]); }
static void floor0_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] - b[i] < 0 ? 0 : a[i] - b[i]); }
static void three_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] + b[i] + k) >> 2); }
static void onto_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(c[i] + a[i]); }
static void masked_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] & 15) * 16 + (b[i] & 15)); }
static void flag_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] > b[i])); }
static void big_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] * 1000 + b[i]); }
static void ge_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(a[i] >= k ? a[i] : b[i]); }
static void notk_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)(!(a[i] > k) ? a[i] : b[i]); }
static void mean4_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) c[i] = (int8_t)((a[i] * 2 + b[i] + k + 2) >> 2); }
static void clamp_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { int x = a[i] * 3 - b[i]; if (x < 0) x = 0; if (x > 200) x = 200; c[i] = (int8_t)x; } }
static void narrow_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { int8_t x = (int8_t)(a[i] + b[i]); if (x > k) x = (int8_t)(x - 7); else x = b[i]; c[i] = x; } }
static void two_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { int x = a[i] + b[i]; c[i] = (int8_t)(x >> 1); b[i] = (int8_t)x; } }
static void place_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { a[i] = (int8_t)(a[i] + k); } }
static void ahead_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { c[i] = (int8_t)(c[i + 1] + a[i]); } }
static void behind_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k) { for (int i = from; i < to; i++) { c[i + 1] = (int8_t)(c[i] + a[i]); } }
static int fsum_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; } return s * 7 + t * 3 + u; }
static int fdot_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] * b[i]; } return s * 7 + t * 3 + u; }
static int fdist_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; s += d < 0 ? -d : d; } return s * 7 + t * 3 + u; }
static int fdiff_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] - b[i]; } return s * 7 + t * 3 + u; }
static int fmix_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] + b[i] * 3; } return s * 7 + t * 3 + u; }
static int fless_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s -= a[i]; } return s * 7 + t * 3 + u; }
static int fsq_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += (a[i] - b[i]) * (a[i] - b[i]); } return s * 7 + t * 3 + u; }
static int fabove_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fleast_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] >= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fatmost_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] <= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feq_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] == b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fne_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] != b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fbetween_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k && b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feither_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k || b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fsome_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i]; } } return s * 7 + t * 3 + u; }
static int fsomed_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i] - b[i]; } } return s * 7 + t * 3 + u; }
static int ftwos_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > b[i]) { s += 2; } } return s * 7 + t * 3 + u; }
static int fmax_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmax2_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (s < a[i]) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmin_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmaxd_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; if (d > s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmind_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] + b[i]; if (d < s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmaxc_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MAX(s, a[i]); } return s * 7 + t * 3 + u; }
static int fminc_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MIN(s, a[i]); } return s * 7 + t * 3 + u; }
static int fthree_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; if (a[i] > k) { t += 1; } if (a[i] > u) { u = a[i]; } } return s * 7 + t * 3 + u; }
static int fwrite_i8(int8_t *c, int8_t *a, int8_t *b, int from, int to, int8_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; c[i] = a[i]; if (b[i] < t) { t = b[i]; } } return s * 7 + t * 3 + u; }
static void over_i8(int8_t *p, int8_t *q, int n) { for (int i = 0; i < n; i++) p[i] = (int8_t)(q[i] * 3 + 1); }
static void add_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] + b[i]); }
static void sub_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] - b[i]); }
static void mul_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] * b[i]); }
static void mix_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] * 3 + b[i] * 5); }
static void mean_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] + b[i] + 1) >> 1); }
static void half_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] + b[i]) >> 1); }
static void gray_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] * 77 + b[i] * 179) >> 8); }
static void bits_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] & b[i]) | (a[i] ^ k)); }
static void inv_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(~a[i]); }
static void neg_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(-a[i]); }
static void left_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] << 1); }
static void right_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] >> 2); }
static void right7_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] + b[i]) >> 7); }
static void most_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > b[i] ? a[i] : b[i]); }
static void least_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] < b[i] ? a[i] : b[i]); }
static void most2_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(b[i] <= a[i] ? a[i] : b[i]); }
static void least2_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(b[i] > a[i] ? a[i] : b[i]); }
static void above_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > k ? a[i] : 0); }
static void nabove_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > k ? 0 : a[i]); }
static void same_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] == b[i] ? 1 : 0); }
static void other_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] != k ? a[i] : b[i]); }
static void dist_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > b[i] ? a[i] - b[i] : b[i] - a[i]); }
static void both_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > b[i] && a[i] < k || b[i] == 3 ? a[i] : b[i]); }
static void prod_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] * b[i]) >> 4); }
static void fill_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(k); }
static void zero_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(0); }
static void square_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] + b[i]) * (a[i] - b[i])); }
static void far_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] > 300 ? a[i] : b[i]); }
static void below0_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] < 0 ? 0 : a[i]); }
static void nest_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(((uint8_t)(a[i] + b[i])) * 2 + 1); }
static void nest2_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(((int8_t)(a[i] - b[i])) >> 1); }
static void sat_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] + b[i] > 255 ? 255 : a[i] + b[i]); }
static void sat2_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] + b[i] > 65535 ? 65535 : a[i] + b[i]); }
static void floor0_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] - b[i] < 0 ? 0 : a[i] - b[i]); }
static void three_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] + b[i] + k) >> 2); }
static void onto_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(c[i] + a[i]); }
static void masked_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] & 15) * 16 + (b[i] & 15)); }
static void flag_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] > b[i])); }
static void big_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] * 1000 + b[i]); }
static void ge_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(a[i] >= k ? a[i] : b[i]); }
static void notk_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)(!(a[i] > k) ? a[i] : b[i]); }
static void mean4_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) c[i] = (uint16_t)((a[i] * 2 + b[i] + k + 2) >> 2); }
static void clamp_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { int x = a[i] * 3 - b[i]; if (x < 0) x = 0; if (x > 200) x = 200; c[i] = (uint16_t)x; } }
static void narrow_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { uint16_t x = (uint16_t)(a[i] + b[i]); if (x > k) x = (uint16_t)(x - 7); else x = b[i]; c[i] = x; } }
static void two_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { int x = a[i] + b[i]; c[i] = (uint16_t)(x >> 1); b[i] = (uint16_t)x; } }
static void place_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { a[i] = (uint16_t)(a[i] + k); } }
static void ahead_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { c[i] = (uint16_t)(c[i + 1] + a[i]); } }
static void behind_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k) { for (int i = from; i < to; i++) { c[i + 1] = (uint16_t)(c[i] + a[i]); } }
static int fsum_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; } return s * 7 + t * 3 + u; }
static int fdot_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] * b[i]; } return s * 7 + t * 3 + u; }
static int fdist_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; s += d < 0 ? -d : d; } return s * 7 + t * 3 + u; }
static int fdiff_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] - b[i]; } return s * 7 + t * 3 + u; }
static int fmix_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] + b[i] * 3; } return s * 7 + t * 3 + u; }
static int fless_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s -= a[i]; } return s * 7 + t * 3 + u; }
static int fsq_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += (a[i] - b[i]) * (a[i] - b[i]); } return s * 7 + t * 3 + u; }
static int fabove_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fleast_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] >= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fatmost_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] <= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feq_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] == b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fne_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] != b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fbetween_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k && b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feither_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k || b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fsome_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i]; } } return s * 7 + t * 3 + u; }
static int fsomed_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i] - b[i]; } } return s * 7 + t * 3 + u; }
static int ftwos_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > b[i]) { s += 2; } } return s * 7 + t * 3 + u; }
static int fmax_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmax2_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (s < a[i]) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmin_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmaxd_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; if (d > s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmind_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] + b[i]; if (d < s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmaxc_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MAX(s, a[i]); } return s * 7 + t * 3 + u; }
static int fminc_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MIN(s, a[i]); } return s * 7 + t * 3 + u; }
static int fthree_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; if (a[i] > k) { t += 1; } if (a[i] > u) { u = a[i]; } } return s * 7 + t * 3 + u; }
static int fwrite_u16(uint16_t *c, uint16_t *a, uint16_t *b, int from, int to, uint16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; c[i] = a[i]; if (b[i] < t) { t = b[i]; } } return s * 7 + t * 3 + u; }
static void over_u16(uint16_t *p, uint16_t *q, int n) { for (int i = 0; i < n; i++) p[i] = (uint16_t)(q[i] * 3 + 1); }
static void add_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] + b[i]); }
static void sub_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] - b[i]); }
static void mul_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] * b[i]); }
static void mix_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] * 3 + b[i] * 5); }
static void mean_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] + b[i] + 1) >> 1); }
static void half_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] + b[i]) >> 1); }
static void gray_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] * 77 + b[i] * 179) >> 8); }
static void bits_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] & b[i]) | (a[i] ^ k)); }
static void inv_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(~a[i]); }
static void neg_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(-a[i]); }
static void left_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] << 1); }
static void right_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] >> 2); }
static void right7_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] + b[i]) >> 7); }
static void most_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > b[i] ? a[i] : b[i]); }
static void least_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] < b[i] ? a[i] : b[i]); }
static void most2_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(b[i] <= a[i] ? a[i] : b[i]); }
static void least2_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(b[i] > a[i] ? a[i] : b[i]); }
static void above_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > k ? a[i] : 0); }
static void nabove_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > k ? 0 : a[i]); }
static void same_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] == b[i] ? 1 : 0); }
static void other_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] != k ? a[i] : b[i]); }
static void dist_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > b[i] ? a[i] - b[i] : b[i] - a[i]); }
static void both_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > b[i] && a[i] < k || b[i] == 3 ? a[i] : b[i]); }
static void prod_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] * b[i]) >> 4); }
static void fill_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(k); }
static void zero_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(0); }
static void square_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] + b[i]) * (a[i] - b[i])); }
static void far_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] > 300 ? a[i] : b[i]); }
static void below0_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] < 0 ? 0 : a[i]); }
static void nest_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(((uint8_t)(a[i] + b[i])) * 2 + 1); }
static void nest2_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(((int8_t)(a[i] - b[i])) >> 1); }
static void sat_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] + b[i] > 255 ? 255 : a[i] + b[i]); }
static void sat2_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] + b[i] > 65535 ? 65535 : a[i] + b[i]); }
static void floor0_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] - b[i] < 0 ? 0 : a[i] - b[i]); }
static void three_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] + b[i] + k) >> 2); }
static void onto_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(c[i] + a[i]); }
static void masked_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] & 15) * 16 + (b[i] & 15)); }
static void flag_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] > b[i])); }
static void big_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] * 1000 + b[i]); }
static void ge_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(a[i] >= k ? a[i] : b[i]); }
static void notk_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)(!(a[i] > k) ? a[i] : b[i]); }
static void mean4_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) c[i] = (int16_t)((a[i] * 2 + b[i] + k + 2) >> 2); }
static void clamp_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { int x = a[i] * 3 - b[i]; if (x < 0) x = 0; if (x > 200) x = 200; c[i] = (int16_t)x; } }
static void narrow_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { int16_t x = (int16_t)(a[i] + b[i]); if (x > k) x = (int16_t)(x - 7); else x = b[i]; c[i] = x; } }
static void two_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { int x = a[i] + b[i]; c[i] = (int16_t)(x >> 1); b[i] = (int16_t)x; } }
static void place_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { a[i] = (int16_t)(a[i] + k); } }
static void ahead_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { c[i] = (int16_t)(c[i + 1] + a[i]); } }
static void behind_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k) { for (int i = from; i < to; i++) { c[i + 1] = (int16_t)(c[i] + a[i]); } }
static int fsum_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; } return s * 7 + t * 3 + u; }
static int fdot_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] * b[i]; } return s * 7 + t * 3 + u; }
static int fdist_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; s += d < 0 ? -d : d; } return s * 7 + t * 3 + u; }
static int fdiff_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] - b[i]; } return s * 7 + t * 3 + u; }
static int fmix_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i] + b[i] * 3; } return s * 7 + t * 3 + u; }
static int fless_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s -= a[i]; } return s * 7 + t * 3 + u; }
static int fsq_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += (a[i] - b[i]) * (a[i] - b[i]); } return s * 7 + t * 3 + u; }
static int fabove_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fleast_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] >= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fatmost_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] <= k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feq_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] == b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fne_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] != b[i]) { s += 1; } } return s * 7 + t * 3 + u; }
static int fbetween_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k && b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int feither_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < k || b[i] > k) { s += 1; } } return s * 7 + t * 3 + u; }
static int fsome_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i]; } } return s * 7 + t * 3 + u; }
static int fsomed_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > k) { s += a[i] - b[i]; } } return s * 7 + t * 3 + u; }
static int ftwos_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > b[i]) { s += 2; } } return s * 7 + t * 3 + u; }
static int fmax_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] > s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmax2_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (s < a[i]) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmin_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { if (a[i] < s) { s = a[i]; } } return s * 7 + t * 3 + u; }
static int fmaxd_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] - b[i]; if (d > s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmind_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { int d = a[i] + b[i]; if (d < s) { s = d; } } return s * 7 + t * 3 + u; }
static int fmaxc_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MAX(s, a[i]); } return s * 7 + t * 3 + u; }
static int fminc_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s = MIN(s, a[i]); } return s * 7 + t * 3 + u; }
static int fthree_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; if (a[i] > k) { t += 1; } if (a[i] > u) { u = a[i]; } } return s * 7 + t * 3 + u; }
static int fwrite_i16(int16_t *c, int16_t *a, int16_t *b, int from, int to, int16_t k, int first) { int s = first, t = first, u = first; for (int i = from; i < to; i++) { s += a[i]; c[i] = a[i]; if (b[i] < t) { t = b[i]; } } return s * 7 + t * 3 + u; }
static void over_i16(int16_t *p, int16_t *q, int n) { for (int i = 0; i < n; i++) p[i] = (int16_t)(q[i] * 3 + 1); }
static uint32_t next(uint32_t x) { return x * 1103515245u + 12345u; }
int main(void) {
    uint32_t x = 12345;
    static uint8_t a_u8[150], b_u8[150], c_u8[150], keep_u8[150], kept_u8[150];
    for (int i = 0; i < 150; i++) {
        x = next(x); int y = (int)(x >> 16); x = next(x); int z = (int)(x >> 16);
        int p = i % 9 == 4 ? 0 : i % 9 == 6 ? 255 : i % 9 == 7 ? y % 20 : y; int q = i % 11 == 5 ? 0 : i % 11 == 6 ? 255 : i % 7 == 2 ? p : z;
        a_u8[i] = (uint8_t)p; b_u8[i] = (uint8_t)q; keep_u8[i] = (uint8_t)p; kept_u8[i] = (uint8_t)q;
    }
    static int8_t a_i8[150], b_i8[150], c_i8[150], keep_i8[150], kept_i8[150];
    for (int i = 0; i < 150; i++) {
        x = next(x); int y = (int)(x >> 16); x = next(x); int z = (int)(x >> 16);
        int p = i % 9 == 4 ? -128 : i % 9 == 6 ? 127 : i % 9 == 7 ? y % 20 : y; int q = i % 11 == 5 ? -128 : i % 11 == 6 ? 127 : i % 7 == 2 ? p : z;
        a_i8[i] = (int8_t)p; b_i8[i] = (int8_t)q; keep_i8[i] = (int8_t)p; kept_i8[i] = (int8_t)q;
    }
    static uint16_t a_u16[150], b_u16[150], c_u16[150], keep_u16[150], kept_u16[150];
    for (int i = 0; i < 150; i++) {
        x = next(x); int y = (int)(x >> 16); x = next(x); int z = (int)(x >> 16);
        int p = i % 9 == 4 ? 0 : i % 9 == 6 ? 65535 : i % 9 == 7 ? y % 20 : y; int q = i % 11 == 5 ? 0 : i % 11 == 6 ? 65535 : i % 7 == 2 ? p : z;
        a_u16[i] = (uint16_t)p; b_u16[i] = (uint16_t)q; keep_u16[i] = (uint16_t)p; kept_u16[i] = (uint16_t)q;
    }
    static int16_t a_i16[150], b_i16[150], c_i16[150], keep_i16[150], kept_i16[150];
    for (int i = 0; i < 150; i++) {
        x = next(x); int y = (int)(x >> 16); x = next(x); int z = (int)(x >> 16);
        int p = i % 9 == 4 ? -32768 : i % 9 == 6 ? 32767 : i % 9 == 7 ? y % 20 : y; int q = i % 11 == 5 ? -32768 : i % 11 == 6 ? 32767 : i % 7 == 2 ? p : z;
        a_i16[i] = (int16_t)p; b_i16[i] = (int16_t)q; keep_i16[i] = (int16_t)p; kept_i16[i] = (int16_t)q;
    }
    int sizes[] = {0, 1, 7, 15, 16, 17, 31, 33, 47, 64, 80, 100, 129};
    int firsts[] = {0, -100000, 100000, 77};
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        add_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("add u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        sub_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("sub u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        mul_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("mul u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        mix_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("mix u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        mean_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("mean u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        half_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("half u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        gray_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("gray u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        bits_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("bits u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        inv_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("inv u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        neg_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("neg u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        left_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("left u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        right_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("right u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        right7_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("right7 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        most_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("most u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        least_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("least u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        most2_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("most2 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        least2_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("least2 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        above_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("above u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        nabove_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("nabove u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        same_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("same u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        other_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("other u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        dist_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("dist u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        both_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("both u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        prod_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("prod u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        fill_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("fill u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        zero_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("zero u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        square_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("square u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        far_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("far u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        below0_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("below0 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        nest_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("nest u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        nest2_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("nest2 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        sat_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("sat u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        sat2_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("sat2 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        floor0_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("floor0 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        three_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("three u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        onto_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("onto u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        masked_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("masked u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        flag_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("flag u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        big_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("big u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        ge_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("ge u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        notk_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("notk u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        mean4_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("mean4 u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        clamp_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("clamp u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        narrow_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("narrow u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        two_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("two u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        place_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("place u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        ahead_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("ahead u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; c_u8[i] = (uint8_t)9; }
        behind_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w], (uint8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u8[i] * 5 + (uint32_t)a_u8[i] * 3 + (uint32_t)b_u8[i]; }
    printf("behind u8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        add_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("add i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        sub_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("sub i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        mul_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("mul i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        mix_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("mix i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        mean_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("mean i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        half_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("half i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        gray_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("gray i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        bits_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("bits i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        inv_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("inv i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        neg_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("neg i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        left_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("left i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        right_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("right i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        right7_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("right7 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        most_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("most i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        least_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("least i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        most2_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("most2 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        least2_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("least2 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        above_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("above i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        nabove_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("nabove i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        same_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("same i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        other_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("other i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        dist_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("dist i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        both_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("both i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        prod_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("prod i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        fill_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("fill i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        zero_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("zero i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        square_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("square i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        far_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("far i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        below0_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("below0 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        nest_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("nest i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        nest2_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("nest2 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        sat_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("sat i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        sat2_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("sat2 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        floor0_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("floor0 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        three_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("three i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        onto_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("onto i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        masked_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("masked i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        flag_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("flag i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        big_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("big i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        ge_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("ge i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        notk_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("notk i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        mean4_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("mean4 i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        clamp_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("clamp i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        narrow_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("narrow i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        two_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("two i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        place_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("place i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        ahead_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("ahead i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; c_i8[i] = (int8_t)9; }
        behind_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w], (int8_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i8[i] * 5 + (uint32_t)a_i8[i] * 3 + (uint32_t)b_i8[i]; }
    printf("behind i8 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        add_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("add u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        sub_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("sub u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        mul_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("mul u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        mix_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("mix u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        mean_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("mean u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        half_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("half u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        gray_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("gray u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        bits_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("bits u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        inv_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("inv u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        neg_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("neg u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        left_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("left u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        right_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("right u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        right7_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("right7 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        most_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("most u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        least_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("least u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        most2_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("most2 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        least2_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("least2 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        above_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("above u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        nabove_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("nabove u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        same_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("same u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        other_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("other u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        dist_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("dist u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        both_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("both u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        prod_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("prod u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        fill_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("fill u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        zero_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("zero u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        square_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("square u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        far_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("far u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        below0_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("below0 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        nest_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("nest u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        nest2_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("nest2 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        sat_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("sat u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        sat2_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("sat2 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        floor0_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("floor0 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        three_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("three u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        onto_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("onto u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        masked_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("masked u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        flag_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("flag u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        big_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("big u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        ge_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("ge u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        notk_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("notk u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        mean4_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("mean4 u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        clamp_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("clamp u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        narrow_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("narrow u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        two_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("two u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        place_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("place u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        ahead_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("ahead u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; c_u16[i] = (uint16_t)9; }
        behind_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w], (uint16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_u16[i] * 5 + (uint32_t)a_u16[i] * 3 + (uint32_t)b_u16[i]; }
    printf("behind u16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        add_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("add i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        sub_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("sub i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        mul_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("mul i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        mix_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("mix i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        mean_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("mean i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        half_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("half i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        gray_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("gray i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        bits_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("bits i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        inv_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("inv i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        neg_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("neg i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        left_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("left i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        right_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("right i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        right7_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("right7 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        most_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("most i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        least_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("least i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        most2_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("most2 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        least2_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("least2 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        above_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("above i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        nabove_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("nabove i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        same_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("same i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        other_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("other i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        dist_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("dist i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        both_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("both i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        prod_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("prod i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        fill_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("fill i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        zero_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("zero i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        square_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("square i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        far_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("far i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        below0_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("below0 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        nest_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("nest i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        nest2_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("nest2 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        sat_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("sat i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        sat2_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("sat2 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        floor0_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("floor0 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        three_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("three i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        onto_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("onto i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        masked_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("masked i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        flag_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("flag i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        big_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("big i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        ge_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("ge i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        notk_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("notk i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        mean4_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("mean4 i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        clamp_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("clamp i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        narrow_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("narrow i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        two_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("two i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        place_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("place i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        ahead_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("ahead i16 %u\n", h); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255};
    for (int w = 0; w < 13; w++) { for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; c_i16[i] = (int16_t)9; }
        behind_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w], (int16_t)ks[w % 4]);
        for (int i = 0; i < 150; i++) h = h * 31 + (uint32_t)c_i16[i] * 5 + (uint32_t)a_i16[i] * 3 + (uint32_t)b_i16[i]; }
    printf("behind i16 %u\n", h); }
    for (int i = 0; i < 150; i++) { a_u8[i] = keep_u8[i]; b_u8[i] = kept_u8[i]; }
    for (int i = 0; i < 150; i++) { a_i8[i] = keep_i8[i]; b_i8[i] = kept_i8[i]; }
    for (int i = 0; i < 150; i++) { a_u16[i] = keep_u16[i]; b_u16[i] = kept_u16[i]; }
    for (int i = 0; i < 150; i++) { a_i16[i] = keep_i16[i]; b_i16[i] = kept_i16[i]; }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsum_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fsum u8 %u %d\n", h, fsum_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdot_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fdot u8 %u %d\n", h, fdot_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdist_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fdist u8 %u %d\n", h, fdist_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdiff_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fdiff u8 %u %d\n", h, fdiff_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmix_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmix u8 %u %d\n", h, fmix_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fless_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fless u8 %u %d\n", h, fless_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsq_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fsq u8 %u %d\n", h, fsq_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fabove_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fabove u8 %u %d\n", h, fabove_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fleast_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fleast u8 %u %d\n", h, fleast_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fatmost_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fatmost u8 %u %d\n", h, fatmost_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feq_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("feq u8 %u %d\n", h, feq_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fne_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fne u8 %u %d\n", h, fne_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fbetween_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fbetween u8 %u %d\n", h, fbetween_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feither_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("feither u8 %u %d\n", h, feither_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsome_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fsome u8 %u %d\n", h, fsome_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsomed_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fsomed u8 %u %d\n", h, fsomed_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)ftwos_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("ftwos u8 %u %d\n", h, ftwos_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmax u8 %u %d\n", h, fmax_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax2_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmax2 u8 %u %d\n", h, fmax2_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmin_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmin u8 %u %d\n", h, fmin_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxd_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxd u8 %u %d\n", h, fmaxd_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmind_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmind u8 %u %d\n", h, fmind_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxc_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxc u8 %u %d\n", h, fmaxc_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fminc_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fminc u8 %u %d\n", h, fminc_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fthree_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fthree u8 %u %d\n", h, fthree_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fwrite_u8(c_u8, a_u8, b_u8, w % 4, w % 4 + sizes[w % 13], (uint8_t)ks[w % 4], firsts[w % 4]);
    printf("fwrite u8 %u %d\n", h, fwrite_u8(c_u8, a_u8, b_u8, 0, 150, (uint8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsum_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fsum i8 %u %d\n", h, fsum_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdot_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fdot i8 %u %d\n", h, fdot_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdist_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fdist i8 %u %d\n", h, fdist_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdiff_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fdiff i8 %u %d\n", h, fdiff_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmix_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmix i8 %u %d\n", h, fmix_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fless_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fless i8 %u %d\n", h, fless_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsq_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fsq i8 %u %d\n", h, fsq_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fabove_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fabove i8 %u %d\n", h, fabove_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fleast_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fleast i8 %u %d\n", h, fleast_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fatmost_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fatmost i8 %u %d\n", h, fatmost_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feq_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("feq i8 %u %d\n", h, feq_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fne_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fne i8 %u %d\n", h, fne_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fbetween_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fbetween i8 %u %d\n", h, fbetween_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feither_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("feither i8 %u %d\n", h, feither_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsome_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fsome i8 %u %d\n", h, fsome_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsomed_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fsomed i8 %u %d\n", h, fsomed_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)ftwos_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("ftwos i8 %u %d\n", h, ftwos_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmax i8 %u %d\n", h, fmax_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax2_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmax2 i8 %u %d\n", h, fmax2_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmin_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmin i8 %u %d\n", h, fmin_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxd_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxd i8 %u %d\n", h, fmaxd_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmind_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmind i8 %u %d\n", h, fmind_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxc_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxc i8 %u %d\n", h, fmaxc_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fminc_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fminc i8 %u %d\n", h, fminc_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fthree_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fthree i8 %u %d\n", h, fthree_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fwrite_i8(c_i8, a_i8, b_i8, w % 4, w % 4 + sizes[w % 13], (int8_t)ks[w % 4], firsts[w % 4]);
    printf("fwrite i8 %u %d\n", h, fwrite_i8(c_i8, a_i8, b_i8, 0, 150, (int8_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsum_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fsum u16 %u %d\n", h, fsum_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdot_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fdot u16 %u %d\n", h, fdot_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdist_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fdist u16 %u %d\n", h, fdist_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdiff_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fdiff u16 %u %d\n", h, fdiff_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmix_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmix u16 %u %d\n", h, fmix_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fless_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fless u16 %u %d\n", h, fless_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsq_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fsq u16 %u %d\n", h, fsq_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fabove_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fabove u16 %u %d\n", h, fabove_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fleast_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fleast u16 %u %d\n", h, fleast_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fatmost_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fatmost u16 %u %d\n", h, fatmost_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feq_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("feq u16 %u %d\n", h, feq_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fne_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fne u16 %u %d\n", h, fne_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fbetween_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fbetween u16 %u %d\n", h, fbetween_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feither_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("feither u16 %u %d\n", h, feither_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsome_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fsome u16 %u %d\n", h, fsome_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsomed_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fsomed u16 %u %d\n", h, fsomed_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)ftwos_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("ftwos u16 %u %d\n", h, ftwos_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmax u16 %u %d\n", h, fmax_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax2_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmax2 u16 %u %d\n", h, fmax2_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmin_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmin u16 %u %d\n", h, fmin_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxd_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxd u16 %u %d\n", h, fmaxd_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmind_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmind u16 %u %d\n", h, fmind_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxc_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxc u16 %u %d\n", h, fmaxc_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fminc_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fminc u16 %u %d\n", h, fminc_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fthree_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fthree u16 %u %d\n", h, fthree_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fwrite_u16(c_u16, a_u16, b_u16, w % 4, w % 4 + sizes[w % 13], (uint16_t)ks[w % 4], firsts[w % 4]);
    printf("fwrite u16 %u %d\n", h, fwrite_u16(c_u16, a_u16, b_u16, 0, 150, (uint16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsum_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fsum i16 %u %d\n", h, fsum_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdot_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fdot i16 %u %d\n", h, fdot_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdist_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fdist i16 %u %d\n", h, fdist_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fdiff_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fdiff i16 %u %d\n", h, fdiff_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmix_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmix i16 %u %d\n", h, fmix_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fless_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fless i16 %u %d\n", h, fless_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsq_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fsq i16 %u %d\n", h, fsq_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fabove_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fabove i16 %u %d\n", h, fabove_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fleast_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fleast i16 %u %d\n", h, fleast_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fatmost_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fatmost i16 %u %d\n", h, fatmost_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feq_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("feq i16 %u %d\n", h, feq_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fne_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fne i16 %u %d\n", h, fne_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fbetween_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fbetween i16 %u %d\n", h, fbetween_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)feither_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("feither i16 %u %d\n", h, feither_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsome_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fsome i16 %u %d\n", h, fsome_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fsomed_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fsomed i16 %u %d\n", h, fsomed_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)ftwos_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("ftwos i16 %u %d\n", h, ftwos_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmax i16 %u %d\n", h, fmax_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmax2_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmax2 i16 %u %d\n", h, fmax2_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmin_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmin i16 %u %d\n", h, fmin_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxd_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxd i16 %u %d\n", h, fmaxd_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmind_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmind i16 %u %d\n", h, fmind_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fmaxc_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fmaxc i16 %u %d\n", h, fmaxc_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fminc_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fminc i16 %u %d\n", h, fminc_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fthree_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fthree i16 %u %d\n", h, fthree_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { uint32_t h = 0; int ks[] = {5, 100, 0, 255}; for (int w = 0; w < 26; w++) h = h * 31 + (uint32_t)fwrite_i16(c_i16, a_i16, b_i16, w % 4, w % 4 + sizes[w % 13], (int16_t)ks[w % 4], firsts[w % 4]);
    printf("fwrite i16 %u %d\n", h, fwrite_i16(c_i16, a_i16, b_i16, 0, 150, (int16_t)5, 0)); }
    { static uint8_t room[140]; uint32_t h = 0;
    for (int apart = 0; apart < 36; apart++) { for (int i = 0; i < 140; i++) room[i] = (uint8_t)(i * 5); over_u8(&room[apart], &room[0], 70); over_u8(&room[30], &room[30 + apart], 70); for (int i = 0; i < 140; i++) h = h * 31 + (uint32_t)room[i]; }
    printf("over u8 %u\n", h); }
    { static int8_t room[140]; uint32_t h = 0;
    for (int apart = 0; apart < 36; apart++) { for (int i = 0; i < 140; i++) room[i] = (int8_t)(i * 5); over_i8(&room[apart], &room[0], 70); over_i8(&room[30], &room[30 + apart], 70); for (int i = 0; i < 140; i++) h = h * 31 + (uint32_t)room[i]; }
    printf("over i8 %u\n", h); }
    { static uint16_t room[140]; uint32_t h = 0;
    for (int apart = 0; apart < 36; apart++) { for (int i = 0; i < 140; i++) room[i] = (uint16_t)(i * 5); over_u16(&room[apart], &room[0], 70); over_u16(&room[30], &room[30 + apart], 70); for (int i = 0; i < 140; i++) h = h * 31 + (uint32_t)room[i]; }
    printf("over u16 %u\n", h); }
    { static int16_t room[140]; uint32_t h = 0;
    for (int apart = 0; apart < 36; apart++) { for (int i = 0; i < 140; i++) room[i] = (int16_t)(i * 5); over_i16(&room[apart], &room[0], 70); over_i16(&room[30], &room[30 + apart], 70); for (int i = 0; i < 140; i++) h = h * 31 + (uint32_t)room[i]; }
    printf("over i16 %u\n", h); }
    return 0;
}
