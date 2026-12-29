#include <stdio.h>
static void turn_u8(unsigned char *c, unsigned char *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_u8(unsigned char *c, unsigned char *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_u8(unsigned char *c, unsigned char *a, unsigned char *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_u8(unsigned char *c, unsigned char *a, unsigned char *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_u8(unsigned char *c, unsigned char *a, unsigned char *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_u8(unsigned char *a, int n) { long long s = 0; unsigned char most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_u8(unsigned char *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_u8(unsigned char *p, unsigned char *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_u8(unsigned char *p, unsigned char *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_u8(unsigned char *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_u8(void) { static unsigned char a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (unsigned char)((i * 37 + i * i) % 251); b[i] = (unsigned char)((i * 29) % 256); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_u8(c, a, n); h_turn = h_turn * 1000003 + sum_u8(c); } printf("turn u8 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_u8(c, a, n, n % 5); h_put = h_put * 1000003 + sum_u8(c); } printf("put u8 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_u8(c, a, b, n); h_mix = h_mix * 1000003 + sum_u8(c); } printf("mix u8 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_u8(c, a, b, n); h_same = h_same * 1000003 + sum_u8(c); } printf("same u8 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_u8(c, a, b, n); h_pick = h_pick * 1000003 + sum_u8(c); } printf("pick u8 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_u8(c, n); h_onto = h_onto * 1000003 + sum_u8(c); } printf("onto u8 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_u8(a, n); } printf("fold u8 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_u8(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_u8(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_u8(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_u8(c); } } printf("over u8 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_u8(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_u8(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_u8(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_u8(c); } } printf("back u8 %lld\n", h_back);
}
static void turn_i8(signed char *c, signed char *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_i8(signed char *c, signed char *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_i8(signed char *c, signed char *a, signed char *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_i8(signed char *c, signed char *a, signed char *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_i8(signed char *c, signed char *a, signed char *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_i8(signed char *a, int n) { long long s = 0; signed char most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_i8(signed char *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_i8(signed char *p, signed char *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_i8(signed char *p, signed char *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_i8(signed char *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_i8(void) { static signed char a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (signed char)((i * 37 + i * i) % 251 - 100); b[i] = (signed char)((i * 29) % 127 - 60); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_i8(c, a, n); h_turn = h_turn * 1000003 + sum_i8(c); } printf("turn i8 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_i8(c, a, n, n % 5); h_put = h_put * 1000003 + sum_i8(c); } printf("put i8 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_i8(c, a, b, n); h_mix = h_mix * 1000003 + sum_i8(c); } printf("mix i8 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_i8(c, a, b, n); h_same = h_same * 1000003 + sum_i8(c); } printf("same i8 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_i8(c, a, b, n); h_pick = h_pick * 1000003 + sum_i8(c); } printf("pick i8 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_i8(c, n); h_onto = h_onto * 1000003 + sum_i8(c); } printf("onto i8 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_i8(a, n); } printf("fold i8 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_i8(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_i8(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_i8(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_i8(c); } } printf("over i8 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_i8(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_i8(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_i8(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_i8(c); } } printf("back i8 %lld\n", h_back);
}
static void turn_u16(unsigned short *c, unsigned short *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_u16(unsigned short *c, unsigned short *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_u16(unsigned short *c, unsigned short *a, unsigned short *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_u16(unsigned short *c, unsigned short *a, unsigned short *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_u16(unsigned short *c, unsigned short *a, unsigned short *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_u16(unsigned short *a, int n) { long long s = 0; unsigned short most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_u16(unsigned short *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_u16(unsigned short *p, unsigned short *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_u16(unsigned short *p, unsigned short *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_u16(unsigned short *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_u16(void) { static unsigned short a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (unsigned short)((i * 37 + i * i) % 251); b[i] = (unsigned short)((i * 29) % 256); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_u16(c, a, n); h_turn = h_turn * 1000003 + sum_u16(c); } printf("turn u16 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_u16(c, a, n, n % 5); h_put = h_put * 1000003 + sum_u16(c); } printf("put u16 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_u16(c, a, b, n); h_mix = h_mix * 1000003 + sum_u16(c); } printf("mix u16 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_u16(c, a, b, n); h_same = h_same * 1000003 + sum_u16(c); } printf("same u16 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_u16(c, a, b, n); h_pick = h_pick * 1000003 + sum_u16(c); } printf("pick u16 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_u16(c, n); h_onto = h_onto * 1000003 + sum_u16(c); } printf("onto u16 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_u16(a, n); } printf("fold u16 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_u16(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_u16(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_u16(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_u16(c); } } printf("over u16 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_u16(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_u16(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_u16(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_u16(c); } } printf("back u16 %lld\n", h_back);
}
static void turn_i16(short *c, short *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_i16(short *c, short *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_i16(short *c, short *a, short *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_i16(short *c, short *a, short *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_i16(short *c, short *a, short *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_i16(short *a, int n) { long long s = 0; short most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_i16(short *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_i16(short *p, short *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_i16(short *p, short *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_i16(short *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_i16(void) { static short a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (short)((i * 37 + i * i) % 251 - 100); b[i] = (short)((i * 29) % 127 - 60); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_i16(c, a, n); h_turn = h_turn * 1000003 + sum_i16(c); } printf("turn i16 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_i16(c, a, n, n % 5); h_put = h_put * 1000003 + sum_i16(c); } printf("put i16 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_i16(c, a, b, n); h_mix = h_mix * 1000003 + sum_i16(c); } printf("mix i16 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_i16(c, a, b, n); h_same = h_same * 1000003 + sum_i16(c); } printf("same i16 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_i16(c, a, b, n); h_pick = h_pick * 1000003 + sum_i16(c); } printf("pick i16 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_i16(c, n); h_onto = h_onto * 1000003 + sum_i16(c); } printf("onto i16 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_i16(a, n); } printf("fold i16 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_i16(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_i16(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_i16(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_i16(c); } } printf("over i16 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_i16(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_i16(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_i16(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_i16(c); } } printf("back i16 %lld\n", h_back);
}
static void turn_int(int *c, int *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_int(int *c, int *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_int(int *c, int *a, int *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_int(int *c, int *a, int *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_int(int *c, int *a, int *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_int(int *a, int n) { long long s = 0; int most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_int(int *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_int(int *p, int *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_int(int *p, int *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_int(int *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_int(void) { static int a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (int)((i * 37 + i * i) % 251 - 100); b[i] = (int)((i * 29) % 127 - 60); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_int(c, a, n); h_turn = h_turn * 1000003 + sum_int(c); } printf("turn int %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_int(c, a, n, n % 5); h_put = h_put * 1000003 + sum_int(c); } printf("put int %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_int(c, a, b, n); h_mix = h_mix * 1000003 + sum_int(c); } printf("mix int %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_int(c, a, b, n); h_same = h_same * 1000003 + sum_int(c); } printf("same int %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_int(c, a, b, n); h_pick = h_pick * 1000003 + sum_int(c); } printf("pick int %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_int(c, n); h_onto = h_onto * 1000003 + sum_int(c); } printf("onto int %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_int(a, n); } printf("fold int %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_int(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_int(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_int(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_int(c); } } printf("over int %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_int(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_int(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_int(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_int(c); } } printf("back int %lld\n", h_back);
}
static void turn_u32(unsigned int *c, unsigned int *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_u32(unsigned int *c, unsigned int *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_u32(unsigned int *c, unsigned int *a, unsigned int *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_u32(unsigned int *c, unsigned int *a, unsigned int *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_u32(unsigned int *c, unsigned int *a, unsigned int *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_u32(unsigned int *a, int n) { long long s = 0; unsigned int most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_u32(unsigned int *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_u32(unsigned int *p, unsigned int *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_u32(unsigned int *p, unsigned int *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_u32(unsigned int *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_u32(void) { static unsigned int a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (unsigned int)((i * 37 + i * i) % 251); b[i] = (unsigned int)((i * 29) % 256); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_u32(c, a, n); h_turn = h_turn * 1000003 + sum_u32(c); } printf("turn u32 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_u32(c, a, n, n % 5); h_put = h_put * 1000003 + sum_u32(c); } printf("put u32 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_u32(c, a, b, n); h_mix = h_mix * 1000003 + sum_u32(c); } printf("mix u32 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_u32(c, a, b, n); h_same = h_same * 1000003 + sum_u32(c); } printf("same u32 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_u32(c, a, b, n); h_pick = h_pick * 1000003 + sum_u32(c); } printf("pick u32 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_u32(c, n); h_onto = h_onto * 1000003 + sum_u32(c); } printf("onto u32 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_u32(a, n); } printf("fold u32 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_u32(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_u32(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_u32(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_u32(c); } } printf("over u32 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_u32(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_u32(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_u32(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_u32(c); } } printf("back u32 %lld\n", h_back);
}
static void turn_i64(long long *c, long long *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_i64(long long *c, long long *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_i64(long long *c, long long *a, long long *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_i64(long long *c, long long *a, long long *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_i64(long long *c, long long *a, long long *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_i64(long long *a, int n) { long long s = 0; long long most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_i64(long long *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_i64(long long *p, long long *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_i64(long long *p, long long *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_i64(long long *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_i64(void) { static long long a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (long long)((i * 37 + i * i) % 251 - 100); b[i] = (long long)((i * 29) % 127 - 60); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_i64(c, a, n); h_turn = h_turn * 1000003 + sum_i64(c); } printf("turn i64 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_i64(c, a, n, n % 5); h_put = h_put * 1000003 + sum_i64(c); } printf("put i64 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_i64(c, a, b, n); h_mix = h_mix * 1000003 + sum_i64(c); } printf("mix i64 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_i64(c, a, b, n); h_same = h_same * 1000003 + sum_i64(c); } printf("same i64 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_i64(c, a, b, n); h_pick = h_pick * 1000003 + sum_i64(c); } printf("pick i64 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_i64(c, n); h_onto = h_onto * 1000003 + sum_i64(c); } printf("onto i64 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_i64(a, n); } printf("fold i64 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_i64(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_i64(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_i64(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_i64(c); } } printf("over i64 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_i64(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_i64(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_i64(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_i64(c); } } printf("back i64 %lld\n", h_back);
}
static void turn_u64(unsigned long long *c, unsigned long long *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_u64(unsigned long long *c, unsigned long long *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_u64(unsigned long long *c, unsigned long long *a, unsigned long long *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_u64(unsigned long long *c, unsigned long long *a, unsigned long long *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_u64(unsigned long long *c, unsigned long long *a, unsigned long long *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static long long fold_u64(unsigned long long *a, int n) { long long s = 0; unsigned long long most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_u64(unsigned long long *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_u64(unsigned long long *p, unsigned long long *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_u64(unsigned long long *p, unsigned long long *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static long long sum_u64(unsigned long long *c) { unsigned long long s = 0; for (int i = 0; i < 100; i++) s = s * 31 + (unsigned long long)(long long)c[i]; return (long long)s; }
static void all_u64(void) { static unsigned long long a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (unsigned long long)((i * 37 + i * i) % 251); b[i] = (unsigned long long)((i * 29) % 256); c[i] = 0; }
    unsigned long long h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_u64(c, a, n); h_turn = h_turn * 1000003 + sum_u64(c); } printf("turn u64 %lld\n", h_turn);
    unsigned long long h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_u64(c, a, n, n % 5); h_put = h_put * 1000003 + sum_u64(c); } printf("put u64 %lld\n", h_put);
    unsigned long long h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_u64(c, a, b, n); h_mix = h_mix * 1000003 + sum_u64(c); } printf("mix u64 %lld\n", h_mix);
    unsigned long long h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_u64(c, a, b, n); h_same = h_same * 1000003 + sum_u64(c); } printf("same u64 %lld\n", h_same);
    unsigned long long h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_u64(c, a, b, n); h_pick = h_pick * 1000003 + sum_u64(c); } printf("pick u64 %lld\n", h_pick);
    unsigned long long h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_u64(c, n); h_onto = h_onto * 1000003 + sum_u64(c); } printf("onto u64 %lld\n", h_onto);
    unsigned long long h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 1000003 + fold_u64(a, n); } printf("fold u64 %lld\n", h_fold);
    unsigned long long h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_u64(c + d * 9, c + 20, n); h_over = h_over * 1000003 + sum_u64(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_u64(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 1000003 + sum_u64(c); } } printf("over u64 %lld\n", h_over);
    unsigned long long h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_u64(c + d * 9, c + 20, n); h_back = h_back * 1000003 + sum_u64(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_u64(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 1000003 + sum_u64(c); } } printf("back u64 %lld\n", h_back);
}
static void turn_f32(float *c, float *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_f32(float *c, float *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_f32(float *c, float *a, float *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_f32(float *c, float *a, float *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_f32(float *c, float *a, float *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static double fold_f32(float *a, int n) { double s = 0; float most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_f32(float *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_f32(float *p, float *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_f32(float *p, float *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static double sum_f32(float *c) { double s = 0; for (int i = 0; i < 100; i++) s = s * 0.75 + c[i]; return s; }
static void all_f32(void) { static float a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (float)(((i * 37) % 23 - 11) * 0.37); b[i] = (float)(((i * 29) % 19 - 9) * 0.61); c[i] = 0; }
    double h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_f32(c, a, n); h_turn = h_turn * 0.875 + sum_f32(c); } printf("turn f32 %.17g\n", h_turn);
    double h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_f32(c, a, n, n % 5); h_put = h_put * 0.875 + sum_f32(c); } printf("put f32 %.17g\n", h_put);
    double h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_f32(c, a, b, n); h_mix = h_mix * 0.875 + sum_f32(c); } printf("mix f32 %.17g\n", h_mix);
    double h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_f32(c, a, b, n); h_same = h_same * 0.875 + sum_f32(c); } printf("same f32 %.17g\n", h_same);
    double h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_f32(c, a, b, n); h_pick = h_pick * 0.875 + sum_f32(c); } printf("pick f32 %.17g\n", h_pick);
    double h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_f32(c, n); h_onto = h_onto * 0.875 + sum_f32(c); } printf("onto f32 %.17g\n", h_onto);
    double h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 0.875 + fold_f32(a, n); } printf("fold f32 %.17g\n", h_fold);
    double h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_f32(c + d * 9, c + 20, n); h_over = h_over * 0.875 + sum_f32(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_f32(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 0.875 + sum_f32(c); } } printf("over f32 %.17g\n", h_over);
    double h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_f32(c + d * 9, c + 20, n); h_back = h_back * 0.875 + sum_f32(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_f32(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 0.875 + sum_f32(c); } } printf("back f32 %.17g\n", h_back);
}
static void turn_float(double *c, double *a, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i]; }
static void put_float(double *c, double *a, int n, int k) { for (int i = 0; i < n; i++) c[k + n - i] = a[i]; }
static void mix_float(double *c, double *a, double *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - i - 1] + b[i]; }
static void same_float(double *c, double *a, double *b, int n) { for (int i = 0; i < n; i++) c[n - i] = a[n - i] - b[n - i]; }
static void pick_float(double *c, double *a, double *b, int n) { for (int i = 0; i < n; i++) c[i] = a[n - 1 - i] > b[i] ? a[n - 1 - i] : b[i]; }
static double fold_float(double *a, int n) { double s = 0; double most = a[0]; int many = 0; for (int i = 0; i < n; i++) { if (a[n - i] > most) most = a[n - i]; if (a[n - i] > 3) many++; } for (int i = 0; i < n; i++) s += a[n - 1 - i]; return s + most + many; }
static void onto_float(double *c, int n) { for (int i = 0; i < n; i++) c[i] = c[n - 1 - i]; }
static void over_float(double *p, double *q, int n) { for (int i = 0; i < n; i++) p[i] = q[n - 1 - i]; }
static void back_float(double *p, double *q, int n) { for (int i = 0; i < n; i++) p[n - i] = q[n - i]; }
static double sum_float(double *c) { double s = 0; for (int i = 0; i < 100; i++) s = s * 0.75 + c[i]; return s; }
static void all_float(void) { static double a[100], b[100], c[100];
    for (int i = 0; i < 100; i++) { a[i] = (double)(((i * 37) % 23 - 11) * 0.37); b[i] = (double)(((i * 29) % 19 - 9) * 0.61); c[i] = 0; }
    double h_turn = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; turn_float(c, a, n); h_turn = h_turn * 0.875 + sum_float(c); } printf("turn float %.17g\n", h_turn);
    double h_put = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; put_float(c, a, n, n % 5); h_put = h_put * 0.875 + sum_float(c); } printf("put float %.17g\n", h_put);
    double h_mix = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; mix_float(c, a, b, n); h_mix = h_mix * 0.875 + sum_float(c); } printf("mix float %.17g\n", h_mix);
    double h_same = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; same_float(c, a, b, n); h_same = h_same * 0.875 + sum_float(c); } printf("same float %.17g\n", h_same);
    double h_pick = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; pick_float(c, a, b, n); h_pick = h_pick * 0.875 + sum_float(c); } printf("pick float %.17g\n", h_pick);
    double h_onto = 0; for (int n = 0; n < 70; n++) { for (int i = 0; i < 100; i++) c[i] = b[i]; onto_float(c, n); h_onto = h_onto * 0.875 + sum_float(c); } printf("onto float %.17g\n", h_onto);
    double h_fold = 0; for (int n = 0; n < 70; n++) { h_fold = h_fold * 0.875 + fold_float(a, n); } printf("fold float %.17g\n", h_fold);
    double h_over = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; over_float(c + d * 9, c + 20, n); h_over = h_over * 0.875 + sum_float(c); for (int i = 0; i < 100; i++) c[i] = b[i]; over_float(c + 20 + d, c + 20 - d * 3, n); h_over = h_over * 0.875 + sum_float(c); } } printf("over float %.17g\n", h_over);
    double h_back = 0; for (int n = 0; n < 70; n++) { for (int d = 0; d < 4; d++) { for (int i = 0; i < 100; i++) c[i] = b[i]; back_float(c + d * 9, c + 20, n); h_back = h_back * 0.875 + sum_float(c); for (int i = 0; i < 100; i++) c[i] = b[i]; back_float(c + 20 + d, c + 20 - d * 3, n); h_back = h_back * 0.875 + sum_float(c); } } printf("back float %.17g\n", h_back);
}
int main(void) {
    all_u8();
    all_i8();
    all_u16();
    all_i16();
    all_int();
    all_u32();
    all_i64();
    all_u64();
    all_f32();
    all_float();
}
