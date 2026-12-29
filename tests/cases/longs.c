#include <stdio.h>
#include <limits.h>
typedef long long i64; typedef unsigned long long u64;
// (one that goes past the greatest wraps, as Surf's do)
#define ADD(a, b) ((T)((u64)(a) + (u64)(b)))
#define SUB(a, b) ((T)((u64)(a) - (u64)(b)))
#define MUL(a, b) ((T)((u64)(a) * (u64)(b)))
#define NEG(a) ((T)(0 - (u64)(a)))
#define SHL(a, n) ((T)((u64)(a) << (n)))
#undef T
#define T i64
static void add_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ADD(a[i], b[i]); }
static void sub_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = SUB(a[i], k); }
static void rsub_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = SUB(k, a[i]); }
static void mul_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], b[i]); }
static void mulk_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], k); }
static void ten_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ADD(MUL(a[i], 10), k); }
static void fifty_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], 50); }
static void odd_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], 12345); }
static void sq_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = SUB(MUL(a[i], a[i]), 1); }
static void hash_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i] ^ (a[i] >> 29), 0x9e3779b97f4a7c15ull); }
static void bits_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = (a[i] & b[i]) ^ (a[i] | k); }
static void inv_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ~a[i]; }
static void shl_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = SHL(a[i], 13); }
static void shr_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] >> 7; }
static void shr63_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] >> 63; }
static void mean_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ADD(a[i], b[i]) >> 1; }
static void fill_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = k; }
static void onto_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ADD(c[i], MUL(a[i], k)); }
static void rev_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[to - 1 - i + from]; }
static void pickgt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? a[i] : k; }
static void somegt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] > k ? a[i] : 0; }
static int countgt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] > b[i]) n++; return n; }
static i64 mostgt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 m = k; for (int i = from; i < to; i++) if (a[i] > m) m = a[i]; return m; }
static i64 tsomgt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 m = k; for (int i = from; i < to; i++) m = m > a[i] ? m : a[i]; return m; }
static i64 sumifgt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] > b[i]) s = ADD(s, a[i]); return s; }
static void picklt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? a[i] : k; }
static void somelt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] < k ? a[i] : 0; }
static int countlt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] < b[i]) n++; return n; }
static i64 mostlt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 m = k; for (int i = from; i < to; i++) if (a[i] < m) m = a[i]; return m; }
static i64 tsomlt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 m = k; for (int i = from; i < to; i++) m = m < a[i] ? m : a[i]; return m; }
static i64 sumiflt_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] < b[i]) s = ADD(s, a[i]); return s; }
static void pickge_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? a[i] : k; }
static void somege_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] >= k ? a[i] : 0; }
static int countge_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] >= b[i]) n++; return n; }
static i64 sumifge_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] >= b[i]) s = ADD(s, a[i]); return s; }
static void pickle_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? a[i] : k; }
static void somele_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] <= k ? a[i] : 0; }
static int countle_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] <= b[i]) n++; return n; }
static i64 sumifle_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] <= b[i]) s = ADD(s, a[i]); return s; }
static void pickeq_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? a[i] : k; }
static void someeq_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] == k ? a[i] : 0; }
static int counteq_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] == b[i]) n++; return n; }
static i64 sumifeq_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] == b[i]) s = ADD(s, a[i]); return s; }
static void pickne_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? a[i] : k; }
static void somene_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] != k ? a[i] : 0; }
static int countne_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] != b[i]) n++; return n; }
static i64 sumifne_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) if (a[i] != b[i]) s = ADD(s, a[i]); return s; }
static void abs_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] < 0 ? NEG(a[i]) : a[i]; }
static void sign_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] < 0 ? k : b[i]; }
static void plus_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = a[i] >= 0 ? a[i] : 0; }
static i64 far_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = 0; for (int i = from; i < to; i++) { i64 d = SUB(a[i], b[i]); s = ADD(s, d < 0 ? NEG(d) : d); } return s; }
static i64 raf_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = 0; for (int i = from; i < to; i++) { i64 d = SUB(a[i], k); s = ADD(s, d > 0 ? d : NEG(d)); } return s; }
static void clamp_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) { i64 x = a[i]; if (x > k) x = k; c[i] = x; } }
static void two_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) { i64 x = a[i]; if ((x > b[i] && x != k) || x == 7) x = MUL(x, 2); else x = b[i]; c[i] = x; } }
static i64 dot_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], b[i])); return s; }
static i64 sqs_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = 0; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], a[i])); return s; }
static i64 rdot_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = 0; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], b[to - 1 - i + from])); return s; }
static i64 less_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) s = SUB(s, a[i] ^ k); return s; }
static i64 flip_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = k; for (int i = from; i < to; i++) s ^= MUL(a[i], 3); return s; }
static i64 prefix_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 s = 0; for (int i = from; i < to; i++) { s = ADD(s, a[i]); c[i] = s; } return s; }
static i64 both_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { i64 m = a[0], l = a[0], s = 0; int n = 0; for (int i = from; i < to; i++) { if (a[i] > m) m = a[i]; if (a[i] < l) l = a[i]; if (a[i] == k) n++; s = ADD(s, a[i]); } return ADD(ADD(SUB(MUL(m, 3), l), n), s); }
static void ahead_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i] = ADD(c[i + 1], k); }
static void behind_i64(i64 *c, i64 *a, i64 *b, int from, int to, i64 k) { for (int i = from; i < to; i++) c[i + 1] = c[i] ^ a[i]; }
static void over_i64(i64 *p, i64 *q, int n, i64 k) { for (int i = 0; i < n; i++) p[i] = MUL(q[i], k); }
static i64 sum_i64(i64 *c) { i64 s = 0; for (int i = 0; i < 40; i++) s = ADD(MUL(s, 31), c[i]); return s; }
#undef T
#define T u64
static void add_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ADD(a[i], b[i]); }
static void sub_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = SUB(a[i], k); }
static void rsub_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = SUB(k, a[i]); }
static void mul_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], b[i]); }
static void mulk_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], k); }
static void ten_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ADD(MUL(a[i], 10), k); }
static void fifty_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], 50); }
static void odd_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i], 12345); }
static void sq_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = SUB(MUL(a[i], a[i]), 1); }
static void hash_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = MUL(a[i] ^ (a[i] >> 29), 0x9e3779b97f4a7c15ull); }
static void bits_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = (a[i] & b[i]) ^ (a[i] | k); }
static void inv_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ~a[i]; }
static void shl_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = SHL(a[i], 13); }
static void shr_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] >> 7; }
static void shr63_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] >> 63; }
static void mean_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ADD(a[i], b[i]) >> 1; }
static void fill_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = k; }
static void onto_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ADD(c[i], MUL(a[i], k)); }
static void rev_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[to - 1 - i + from]; }
static void pickgt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] > b[i] ? a[i] : k; }
static void somegt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] > k ? a[i] : 0; }
static int countgt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] > b[i]) n++; return n; }
static u64 mostgt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 m = k; for (int i = from; i < to; i++) if (a[i] > m) m = a[i]; return m; }
static u64 tsomgt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 m = k; for (int i = from; i < to; i++) m = m > a[i] ? m : a[i]; return m; }
static u64 sumifgt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] > b[i]) s = ADD(s, a[i]); return s; }
static void picklt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] < b[i] ? a[i] : k; }
static void somelt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] < k ? a[i] : 0; }
static int countlt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] < b[i]) n++; return n; }
static u64 mostlt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 m = k; for (int i = from; i < to; i++) if (a[i] < m) m = a[i]; return m; }
static u64 tsomlt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 m = k; for (int i = from; i < to; i++) m = m < a[i] ? m : a[i]; return m; }
static u64 sumiflt_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] < b[i]) s = ADD(s, a[i]); return s; }
static void pickge_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] >= b[i] ? a[i] : k; }
static void somege_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] >= k ? a[i] : 0; }
static int countge_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] >= b[i]) n++; return n; }
static u64 sumifge_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] >= b[i]) s = ADD(s, a[i]); return s; }
static void pickle_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] <= b[i] ? a[i] : k; }
static void somele_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] <= k ? a[i] : 0; }
static int countle_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] <= b[i]) n++; return n; }
static u64 sumifle_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] <= b[i]) s = ADD(s, a[i]); return s; }
static void pickeq_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] == b[i] ? a[i] : k; }
static void someeq_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] == k ? a[i] : 0; }
static int counteq_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] == b[i]) n++; return n; }
static u64 sumifeq_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] == b[i]) s = ADD(s, a[i]); return s; }
static void pickne_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] != b[i] ? a[i] : k; }
static void somene_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = a[i] != k ? a[i] : 0; }
static int countne_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { int n = 0; for (int i = from; i < to; i++) if (a[i] != b[i]) n++; return n; }
static u64 sumifne_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) if (a[i] != b[i]) s = ADD(s, a[i]); return s; }
static void clamp_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) { u64 x = a[i]; if (x > k) x = k; c[i] = x; } }
static void two_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) { u64 x = a[i]; if ((x > b[i] && x != k) || x == 7) x = MUL(x, 2); else x = b[i]; c[i] = x; } }
static u64 dot_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], b[i])); return s; }
static u64 sqs_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = 0; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], a[i])); return s; }
static u64 rdot_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = 0; for (int i = from; i < to; i++) s = ADD(s, MUL(a[i], b[to - 1 - i + from])); return s; }
static u64 less_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) s = SUB(s, a[i] ^ k); return s; }
static u64 flip_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = k; for (int i = from; i < to; i++) s ^= MUL(a[i], 3); return s; }
static u64 prefix_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 s = 0; for (int i = from; i < to; i++) { s = ADD(s, a[i]); c[i] = s; } return s; }
static u64 both_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { u64 m = a[0], l = a[0], s = 0; int n = 0; for (int i = from; i < to; i++) { if (a[i] > m) m = a[i]; if (a[i] < l) l = a[i]; if (a[i] == k) n++; s = ADD(s, a[i]); } return ADD(ADD(SUB(MUL(m, 3), l), n), s); }
static void ahead_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i] = ADD(c[i + 1], k); }
static void behind_u64(u64 *c, u64 *a, u64 *b, int from, int to, u64 k) { for (int i = from; i < to; i++) c[i + 1] = c[i] ^ a[i]; }
static void over_u64(u64 *p, u64 *q, int n, u64 k) { for (int i = 0; i < n; i++) p[i] = MUL(q[i], k); }
static u64 sum_u64(u64 *c) { u64 s = 0; for (int i = 0; i < 40; i++) s = ADD(MUL(s, 31), c[i]); return s; }
#undef T
#define T i64
static void all_i64(void) { static i64 a[40], b[40], c[40]; i64 ks[5]; u64 x = 88172645463325252ull;
    for (int i = 0; i < 40; i++) { x = x * 6364136223846793005ull + 1442695040888963407ull; u64 r = x >> 40; u64 v = i % 9 == 0 ? 0 : i % 9 == 1 ? 9223372036854775807ull : i % 9 == 2 ? 9223372036854775808ull : i % 9 == 3 ? 18446744073709551615ull : i % 9 == 4 ? r % 5 : i % 9 == 5 ? 0ull - r % 100 : i % 9 == 6 ? 4294967296ull * (r % 7) + 4294967295ull : x; a[i] = (i64)v; b[i] = (i64)(i % 4 == 1 ? v : x >> (i % 64)); c[i] = 0; }
    ks[0] = 3; ks[1] = a[1]; ks[2] = a[2]; ks[3] = a[3]; ks[4] = a[8];
    i64 h_add = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; add_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_add = ADD(MUL(h_add, 1000003), sum_i64(c)); } printf("add i64 %lld\n", h_add);
    i64 h_sub = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; sub_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sub = ADD(MUL(h_sub, 1000003), sum_i64(c)); } printf("sub i64 %lld\n", h_sub);
    i64 h_rsub = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; rsub_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rsub = ADD(MUL(h_rsub, 1000003), sum_i64(c)); } printf("rsub i64 %lld\n", h_rsub);
    i64 h_mul = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mul_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mul = ADD(MUL(h_mul, 1000003), sum_i64(c)); } printf("mul i64 %lld\n", h_mul);
    i64 h_mulk = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mulk_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mulk = ADD(MUL(h_mulk, 1000003), sum_i64(c)); } printf("mulk i64 %lld\n", h_mulk);
    i64 h_ten = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; ten_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_ten = ADD(MUL(h_ten, 1000003), sum_i64(c)); } printf("ten i64 %lld\n", h_ten);
    i64 h_fifty = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; fifty_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_fifty = ADD(MUL(h_fifty, 1000003), sum_i64(c)); } printf("fifty i64 %lld\n", h_fifty);
    i64 h_odd = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; odd_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_odd = ADD(MUL(h_odd, 1000003), sum_i64(c)); } printf("odd i64 %lld\n", h_odd);
    i64 h_sq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; sq_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sq = ADD(MUL(h_sq, 1000003), sum_i64(c)); } printf("sq i64 %lld\n", h_sq);
    i64 h_hash = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; hash_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_hash = ADD(MUL(h_hash, 1000003), sum_i64(c)); } printf("hash i64 %lld\n", h_hash);
    i64 h_bits = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; bits_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_bits = ADD(MUL(h_bits, 1000003), sum_i64(c)); } printf("bits i64 %lld\n", h_bits);
    i64 h_inv = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; inv_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_inv = ADD(MUL(h_inv, 1000003), sum_i64(c)); } printf("inv i64 %lld\n", h_inv);
    i64 h_shl = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shl_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shl = ADD(MUL(h_shl, 1000003), sum_i64(c)); } printf("shl i64 %lld\n", h_shl);
    i64 h_shr = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shr_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shr = ADD(MUL(h_shr, 1000003), sum_i64(c)); } printf("shr i64 %lld\n", h_shr);
    i64 h_shr63 = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shr63_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shr63 = ADD(MUL(h_shr63, 1000003), sum_i64(c)); } printf("shr63 i64 %lld\n", h_shr63);
    i64 h_mean = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mean_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mean = ADD(MUL(h_mean, 1000003), sum_i64(c)); } printf("mean i64 %lld\n", h_mean);
    i64 h_fill = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; fill_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_fill = ADD(MUL(h_fill, 1000003), sum_i64(c)); } printf("fill i64 %lld\n", h_fill);
    i64 h_onto = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; onto_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_onto = ADD(MUL(h_onto, 1000003), sum_i64(c)); } printf("onto i64 %lld\n", h_onto);
    i64 h_rev = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; rev_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rev = ADD(MUL(h_rev, 1000003), sum_i64(c)); } printf("rev i64 %lld\n", h_rev);
    i64 h_pickgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickgt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickgt = ADD(MUL(h_pickgt, 1000003), sum_i64(c)); } printf("pickgt i64 %lld\n", h_pickgt);
    i64 h_somegt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somegt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somegt = ADD(MUL(h_somegt, 1000003), sum_i64(c)); } printf("somegt i64 %lld\n", h_somegt);
    i64 h_countgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = countgt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countgt = ADD(ADD(MUL(h_countgt, 1000003), got), sum_i64(c)); } } printf("countgt i64 %lld\n", h_countgt);
    i64 h_mostgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = mostgt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mostgt = ADD(ADD(MUL(h_mostgt, 1000003), got), sum_i64(c)); } } printf("mostgt i64 %lld\n", h_mostgt);
    i64 h_tsomgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = tsomgt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_tsomgt = ADD(ADD(MUL(h_tsomgt, 1000003), got), sum_i64(c)); } } printf("tsomgt i64 %lld\n", h_tsomgt);
    i64 h_sumifgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumifgt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifgt = ADD(ADD(MUL(h_sumifgt, 1000003), got), sum_i64(c)); } } printf("sumifgt i64 %lld\n", h_sumifgt);
    i64 h_picklt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; picklt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_picklt = ADD(MUL(h_picklt, 1000003), sum_i64(c)); } printf("picklt i64 %lld\n", h_picklt);
    i64 h_somelt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somelt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somelt = ADD(MUL(h_somelt, 1000003), sum_i64(c)); } printf("somelt i64 %lld\n", h_somelt);
    i64 h_countlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = countlt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countlt = ADD(ADD(MUL(h_countlt, 1000003), got), sum_i64(c)); } } printf("countlt i64 %lld\n", h_countlt);
    i64 h_mostlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = mostlt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mostlt = ADD(ADD(MUL(h_mostlt, 1000003), got), sum_i64(c)); } } printf("mostlt i64 %lld\n", h_mostlt);
    i64 h_tsomlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = tsomlt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_tsomlt = ADD(ADD(MUL(h_tsomlt, 1000003), got), sum_i64(c)); } } printf("tsomlt i64 %lld\n", h_tsomlt);
    i64 h_sumiflt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumiflt_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumiflt = ADD(ADD(MUL(h_sumiflt, 1000003), got), sum_i64(c)); } } printf("sumiflt i64 %lld\n", h_sumiflt);
    i64 h_pickge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickge_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickge = ADD(MUL(h_pickge, 1000003), sum_i64(c)); } printf("pickge i64 %lld\n", h_pickge);
    i64 h_somege = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somege_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somege = ADD(MUL(h_somege, 1000003), sum_i64(c)); } printf("somege i64 %lld\n", h_somege);
    i64 h_countge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = countge_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countge = ADD(ADD(MUL(h_countge, 1000003), got), sum_i64(c)); } } printf("countge i64 %lld\n", h_countge);
    i64 h_sumifge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumifge_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifge = ADD(ADD(MUL(h_sumifge, 1000003), got), sum_i64(c)); } } printf("sumifge i64 %lld\n", h_sumifge);
    i64 h_pickle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickle_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickle = ADD(MUL(h_pickle, 1000003), sum_i64(c)); } printf("pickle i64 %lld\n", h_pickle);
    i64 h_somele = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somele_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somele = ADD(MUL(h_somele, 1000003), sum_i64(c)); } printf("somele i64 %lld\n", h_somele);
    i64 h_countle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = countle_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countle = ADD(ADD(MUL(h_countle, 1000003), got), sum_i64(c)); } } printf("countle i64 %lld\n", h_countle);
    i64 h_sumifle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumifle_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifle = ADD(ADD(MUL(h_sumifle, 1000003), got), sum_i64(c)); } } printf("sumifle i64 %lld\n", h_sumifle);
    i64 h_pickeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickeq_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickeq = ADD(MUL(h_pickeq, 1000003), sum_i64(c)); } printf("pickeq i64 %lld\n", h_pickeq);
    i64 h_someeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; someeq_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_someeq = ADD(MUL(h_someeq, 1000003), sum_i64(c)); } printf("someeq i64 %lld\n", h_someeq);
    i64 h_counteq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = counteq_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_counteq = ADD(ADD(MUL(h_counteq, 1000003), got), sum_i64(c)); } } printf("counteq i64 %lld\n", h_counteq);
    i64 h_sumifeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumifeq_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifeq = ADD(ADD(MUL(h_sumifeq, 1000003), got), sum_i64(c)); } } printf("sumifeq i64 %lld\n", h_sumifeq);
    i64 h_pickne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickne_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickne = ADD(MUL(h_pickne, 1000003), sum_i64(c)); } printf("pickne i64 %lld\n", h_pickne);
    i64 h_somene = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somene_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somene = ADD(MUL(h_somene, 1000003), sum_i64(c)); } printf("somene i64 %lld\n", h_somene);
    i64 h_countne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = countne_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countne = ADD(ADD(MUL(h_countne, 1000003), got), sum_i64(c)); } } printf("countne i64 %lld\n", h_countne);
    i64 h_sumifne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sumifne_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifne = ADD(ADD(MUL(h_sumifne, 1000003), got), sum_i64(c)); } } printf("sumifne i64 %lld\n", h_sumifne);
    i64 h_abs = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; abs_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_abs = ADD(MUL(h_abs, 1000003), sum_i64(c)); } printf("abs i64 %lld\n", h_abs);
    i64 h_sign = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; sign_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sign = ADD(MUL(h_sign, 1000003), sum_i64(c)); } printf("sign i64 %lld\n", h_sign);
    i64 h_plus = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; plus_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_plus = ADD(MUL(h_plus, 1000003), sum_i64(c)); } printf("plus i64 %lld\n", h_plus);
    i64 h_far = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = far_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_far = ADD(ADD(MUL(h_far, 1000003), got), sum_i64(c)); } } printf("far i64 %lld\n", h_far);
    i64 h_raf = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = raf_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_raf = ADD(ADD(MUL(h_raf, 1000003), got), sum_i64(c)); } } printf("raf i64 %lld\n", h_raf);
    i64 h_clamp = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; clamp_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_clamp = ADD(MUL(h_clamp, 1000003), sum_i64(c)); } printf("clamp i64 %lld\n", h_clamp);
    i64 h_two = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; two_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_two = ADD(MUL(h_two, 1000003), sum_i64(c)); } printf("two i64 %lld\n", h_two);
    i64 h_dot = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = dot_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_dot = ADD(ADD(MUL(h_dot, 1000003), got), sum_i64(c)); } } printf("dot i64 %lld\n", h_dot);
    i64 h_sqs = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = sqs_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sqs = ADD(ADD(MUL(h_sqs, 1000003), got), sum_i64(c)); } } printf("sqs i64 %lld\n", h_sqs);
    i64 h_rdot = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = rdot_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rdot = ADD(ADD(MUL(h_rdot, 1000003), got), sum_i64(c)); } } printf("rdot i64 %lld\n", h_rdot);
    i64 h_less = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = less_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_less = ADD(ADD(MUL(h_less, 1000003), got), sum_i64(c)); } } printf("less i64 %lld\n", h_less);
    i64 h_flip = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = flip_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_flip = ADD(ADD(MUL(h_flip, 1000003), got), sum_i64(c)); } } printf("flip i64 %lld\n", h_flip);
    i64 h_prefix = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = prefix_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_prefix = ADD(ADD(MUL(h_prefix, 1000003), got), sum_i64(c)); } } printf("prefix i64 %lld\n", h_prefix);
    i64 h_both = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { i64 got = both_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_both = ADD(ADD(MUL(h_both, 1000003), got), sum_i64(c)); } } printf("both i64 %lld\n", h_both);
    i64 h_ahead = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; ahead_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_ahead = ADD(MUL(h_ahead, 1000003), sum_i64(c)); } printf("ahead i64 %lld\n", h_ahead);
    i64 h_behind = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; behind_i64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_behind = ADD(MUL(h_behind, 1000003), sum_i64(c)); } printf("behind i64 %lld\n", h_behind);
    i64 h = 0; for (int n = 0; n < 17; n++) for (int d = 0; d < 5; d++) { for (int i = 0; i < 40; i++) c[i] = b[i]; over_i64(c + d * 3, c + 6, n, ks[d]); h = ADD(MUL(h, 1000003), sum_i64(c)); } printf("over i64 %lld\n", h);
}
#undef T
#define T u64
static void all_u64(void) { static u64 a[40], b[40], c[40]; u64 ks[5]; u64 x = 88172645463325252ull;
    for (int i = 0; i < 40; i++) { x = x * 6364136223846793005ull + 1442695040888963407ull; u64 r = x >> 40; u64 v = i % 9 == 0 ? 0 : i % 9 == 1 ? 9223372036854775807ull : i % 9 == 2 ? 9223372036854775808ull : i % 9 == 3 ? 18446744073709551615ull : i % 9 == 4 ? r % 5 : i % 9 == 5 ? 0ull - r % 100 : i % 9 == 6 ? 4294967296ull * (r % 7) + 4294967295ull : x; a[i] = (u64)v; b[i] = (u64)(i % 4 == 1 ? v : x >> (i % 64)); c[i] = 0; }
    ks[0] = 3; ks[1] = a[1]; ks[2] = a[2]; ks[3] = a[3]; ks[4] = a[8];
    u64 h_add = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; add_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_add = ADD(MUL(h_add, 1000003), sum_u64(c)); } printf("add u64 %llu\n", h_add);
    u64 h_sub = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; sub_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sub = ADD(MUL(h_sub, 1000003), sum_u64(c)); } printf("sub u64 %llu\n", h_sub);
    u64 h_rsub = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; rsub_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rsub = ADD(MUL(h_rsub, 1000003), sum_u64(c)); } printf("rsub u64 %llu\n", h_rsub);
    u64 h_mul = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mul_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mul = ADD(MUL(h_mul, 1000003), sum_u64(c)); } printf("mul u64 %llu\n", h_mul);
    u64 h_mulk = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mulk_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mulk = ADD(MUL(h_mulk, 1000003), sum_u64(c)); } printf("mulk u64 %llu\n", h_mulk);
    u64 h_ten = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; ten_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_ten = ADD(MUL(h_ten, 1000003), sum_u64(c)); } printf("ten u64 %llu\n", h_ten);
    u64 h_fifty = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; fifty_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_fifty = ADD(MUL(h_fifty, 1000003), sum_u64(c)); } printf("fifty u64 %llu\n", h_fifty);
    u64 h_odd = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; odd_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_odd = ADD(MUL(h_odd, 1000003), sum_u64(c)); } printf("odd u64 %llu\n", h_odd);
    u64 h_sq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; sq_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sq = ADD(MUL(h_sq, 1000003), sum_u64(c)); } printf("sq u64 %llu\n", h_sq);
    u64 h_hash = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; hash_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_hash = ADD(MUL(h_hash, 1000003), sum_u64(c)); } printf("hash u64 %llu\n", h_hash);
    u64 h_bits = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; bits_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_bits = ADD(MUL(h_bits, 1000003), sum_u64(c)); } printf("bits u64 %llu\n", h_bits);
    u64 h_inv = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; inv_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_inv = ADD(MUL(h_inv, 1000003), sum_u64(c)); } printf("inv u64 %llu\n", h_inv);
    u64 h_shl = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shl_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shl = ADD(MUL(h_shl, 1000003), sum_u64(c)); } printf("shl u64 %llu\n", h_shl);
    u64 h_shr = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shr_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shr = ADD(MUL(h_shr, 1000003), sum_u64(c)); } printf("shr u64 %llu\n", h_shr);
    u64 h_shr63 = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; shr63_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_shr63 = ADD(MUL(h_shr63, 1000003), sum_u64(c)); } printf("shr63 u64 %llu\n", h_shr63);
    u64 h_mean = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; mean_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mean = ADD(MUL(h_mean, 1000003), sum_u64(c)); } printf("mean u64 %llu\n", h_mean);
    u64 h_fill = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; fill_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_fill = ADD(MUL(h_fill, 1000003), sum_u64(c)); } printf("fill u64 %llu\n", h_fill);
    u64 h_onto = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; onto_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_onto = ADD(MUL(h_onto, 1000003), sum_u64(c)); } printf("onto u64 %llu\n", h_onto);
    u64 h_rev = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; rev_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rev = ADD(MUL(h_rev, 1000003), sum_u64(c)); } printf("rev u64 %llu\n", h_rev);
    u64 h_pickgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickgt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickgt = ADD(MUL(h_pickgt, 1000003), sum_u64(c)); } printf("pickgt u64 %llu\n", h_pickgt);
    u64 h_somegt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somegt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somegt = ADD(MUL(h_somegt, 1000003), sum_u64(c)); } printf("somegt u64 %llu\n", h_somegt);
    u64 h_countgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = countgt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countgt = ADD(ADD(MUL(h_countgt, 1000003), got), sum_u64(c)); } } printf("countgt u64 %llu\n", h_countgt);
    u64 h_mostgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = mostgt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mostgt = ADD(ADD(MUL(h_mostgt, 1000003), got), sum_u64(c)); } } printf("mostgt u64 %llu\n", h_mostgt);
    u64 h_tsomgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = tsomgt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_tsomgt = ADD(ADD(MUL(h_tsomgt, 1000003), got), sum_u64(c)); } } printf("tsomgt u64 %llu\n", h_tsomgt);
    u64 h_sumifgt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumifgt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifgt = ADD(ADD(MUL(h_sumifgt, 1000003), got), sum_u64(c)); } } printf("sumifgt u64 %llu\n", h_sumifgt);
    u64 h_picklt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; picklt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_picklt = ADD(MUL(h_picklt, 1000003), sum_u64(c)); } printf("picklt u64 %llu\n", h_picklt);
    u64 h_somelt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somelt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somelt = ADD(MUL(h_somelt, 1000003), sum_u64(c)); } printf("somelt u64 %llu\n", h_somelt);
    u64 h_countlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = countlt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countlt = ADD(ADD(MUL(h_countlt, 1000003), got), sum_u64(c)); } } printf("countlt u64 %llu\n", h_countlt);
    u64 h_mostlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = mostlt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_mostlt = ADD(ADD(MUL(h_mostlt, 1000003), got), sum_u64(c)); } } printf("mostlt u64 %llu\n", h_mostlt);
    u64 h_tsomlt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = tsomlt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_tsomlt = ADD(ADD(MUL(h_tsomlt, 1000003), got), sum_u64(c)); } } printf("tsomlt u64 %llu\n", h_tsomlt);
    u64 h_sumiflt = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumiflt_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumiflt = ADD(ADD(MUL(h_sumiflt, 1000003), got), sum_u64(c)); } } printf("sumiflt u64 %llu\n", h_sumiflt);
    u64 h_pickge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickge_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickge = ADD(MUL(h_pickge, 1000003), sum_u64(c)); } printf("pickge u64 %llu\n", h_pickge);
    u64 h_somege = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somege_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somege = ADD(MUL(h_somege, 1000003), sum_u64(c)); } printf("somege u64 %llu\n", h_somege);
    u64 h_countge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = countge_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countge = ADD(ADD(MUL(h_countge, 1000003), got), sum_u64(c)); } } printf("countge u64 %llu\n", h_countge);
    u64 h_sumifge = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumifge_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifge = ADD(ADD(MUL(h_sumifge, 1000003), got), sum_u64(c)); } } printf("sumifge u64 %llu\n", h_sumifge);
    u64 h_pickle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickle_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickle = ADD(MUL(h_pickle, 1000003), sum_u64(c)); } printf("pickle u64 %llu\n", h_pickle);
    u64 h_somele = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somele_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somele = ADD(MUL(h_somele, 1000003), sum_u64(c)); } printf("somele u64 %llu\n", h_somele);
    u64 h_countle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = countle_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countle = ADD(ADD(MUL(h_countle, 1000003), got), sum_u64(c)); } } printf("countle u64 %llu\n", h_countle);
    u64 h_sumifle = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumifle_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifle = ADD(ADD(MUL(h_sumifle, 1000003), got), sum_u64(c)); } } printf("sumifle u64 %llu\n", h_sumifle);
    u64 h_pickeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickeq_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickeq = ADD(MUL(h_pickeq, 1000003), sum_u64(c)); } printf("pickeq u64 %llu\n", h_pickeq);
    u64 h_someeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; someeq_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_someeq = ADD(MUL(h_someeq, 1000003), sum_u64(c)); } printf("someeq u64 %llu\n", h_someeq);
    u64 h_counteq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = counteq_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_counteq = ADD(ADD(MUL(h_counteq, 1000003), got), sum_u64(c)); } } printf("counteq u64 %llu\n", h_counteq);
    u64 h_sumifeq = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumifeq_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifeq = ADD(ADD(MUL(h_sumifeq, 1000003), got), sum_u64(c)); } } printf("sumifeq u64 %llu\n", h_sumifeq);
    u64 h_pickne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; pickne_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_pickne = ADD(MUL(h_pickne, 1000003), sum_u64(c)); } printf("pickne u64 %llu\n", h_pickne);
    u64 h_somene = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; somene_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_somene = ADD(MUL(h_somene, 1000003), sum_u64(c)); } printf("somene u64 %llu\n", h_somene);
    u64 h_countne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = countne_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_countne = ADD(ADD(MUL(h_countne, 1000003), got), sum_u64(c)); } } printf("countne u64 %llu\n", h_countne);
    u64 h_sumifne = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sumifne_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sumifne = ADD(ADD(MUL(h_sumifne, 1000003), got), sum_u64(c)); } } printf("sumifne u64 %llu\n", h_sumifne);
    u64 h_clamp = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; clamp_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_clamp = ADD(MUL(h_clamp, 1000003), sum_u64(c)); } printf("clamp u64 %llu\n", h_clamp);
    u64 h_two = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; two_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_two = ADD(MUL(h_two, 1000003), sum_u64(c)); } printf("two u64 %llu\n", h_two);
    u64 h_dot = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = dot_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_dot = ADD(ADD(MUL(h_dot, 1000003), got), sum_u64(c)); } } printf("dot u64 %llu\n", h_dot);
    u64 h_sqs = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = sqs_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_sqs = ADD(ADD(MUL(h_sqs, 1000003), got), sum_u64(c)); } } printf("sqs u64 %llu\n", h_sqs);
    u64 h_rdot = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = rdot_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_rdot = ADD(ADD(MUL(h_rdot, 1000003), got), sum_u64(c)); } } printf("rdot u64 %llu\n", h_rdot);
    u64 h_less = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = less_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_less = ADD(ADD(MUL(h_less, 1000003), got), sum_u64(c)); } } printf("less u64 %llu\n", h_less);
    u64 h_flip = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = flip_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_flip = ADD(ADD(MUL(h_flip, 1000003), got), sum_u64(c)); } } printf("flip u64 %llu\n", h_flip);
    u64 h_prefix = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = prefix_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_prefix = ADD(ADD(MUL(h_prefix, 1000003), got), sum_u64(c)); } } printf("prefix u64 %llu\n", h_prefix);
    u64 h_both = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; { u64 got = both_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_both = ADD(ADD(MUL(h_both, 1000003), got), sum_u64(c)); } } printf("both u64 %llu\n", h_both);
    u64 h_ahead = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; ahead_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_ahead = ADD(MUL(h_ahead, 1000003), sum_u64(c)); } printf("ahead u64 %llu\n", h_ahead);
    u64 h_behind = 0; for (int n = 0; n < 90; n++) { for (int i = 0; i < 40; i++) c[i] = b[i]; behind_u64(c, a, b, n % 4, n % 4 + n / 5 * 2, ks[n % 5]); h_behind = ADD(MUL(h_behind, 1000003), sum_u64(c)); } printf("behind u64 %llu\n", h_behind);
    u64 h = 0; for (int n = 0; n < 17; n++) for (int d = 0; d < 5; d++) { for (int i = 0; i < 40; i++) c[i] = b[i]; over_u64(c + d * 3, c + 6, n, ks[d]); h = ADD(MUL(h, 1000003), sum_u64(c)); } printf("over u64 %llu\n", h);
}
int main(void) { all_i64(); all_u64(); }
