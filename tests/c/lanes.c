/* gcc's vectors: every operator, numbers of every size, compared, shuffled, converted, in structs, given and given back */
#include <stdint.h>
#include <stdio.h>

typedef int v4i __attribute__((vector_size(16)));
typedef unsigned char v16u __attribute__((vector_size(sizeof(char) * 16)));
typedef short v8s __attribute__((__vector_size__(16)));
typedef float v4f __attribute__((vector_size(16)));
typedef double v2d __attribute__((vector_size(16)));
typedef long long v2l __attribute__((vector_size(16)));
typedef uint64_t v4u __attribute__((vector_size(32)));
typedef struct { char c; v4f at; int n; } Point;

static v4i global = {1, -2, 3};
static v4f line(v4f a, v4f b, float t) { return a + (b - a) * t; }
static void more(v4i *v, int by) { *v += by; (*v)[2] = 100; }

#define ALL(v, n, f) do { for (int i = 0; i < n; i++) printf(f " ", (v)[i]); printf("\n"); } while (0)

int main(void) {
    v4i a = {1, 2, 3, 4}, b = {-4, 3, -2, 1};
    ALL(a + b, 4, "%d"); ALL(a - b, 4, "%d"); ALL(a * b, 4, "%d"); ALL(a / b, 4, "%d"); ALL(a % b, 4, "%d");
    ALL(a & b, 4, "%d"); ALL(a | b, 4, "%d"); ALL(a ^ b, 4, "%d"); ALL(a << b[3], 4, "%d"); ALL(b >> 1, 4, "%d"); ALL(-b, 4, "%d"); ALL(~a, 4, "%d");
    ALL(a < b, 4, "%d"); ALL(a == 3, 4, "%d"); ALL(2 >= a, 4, "%d"); ALL((a - 1) == 0, 4, "%d");
    v16u u; for (int i = 0; i < 16; i++) u[i] = (unsigned char)(i * 17);
    u += 10; u ^= 0x55; ALL(u, 16, "%d"); ALL(u > 128, 16, "%d");
    v8s s = {32767, -32768, 1, 2, 3, 4, 5, 6}; s = s * 2 + 1; ALL(s, 8, "%d");
    v4f f = {0, 1.5f, -2.25f, 1e10f}; ALL(-f, 4, "%g"); ALL(line(f, f * 2, 0.5f), 4, "%g"); ALL(f < 1.0f, 4, "%d");
    v2d d = {1, 3}; ALL(d / 3, 2, "%.17g");
    v2l l = {1ll << 40, -1}; l -= 1; ALL(l, 2, "%lld");
    v4u w = {1, 2, 3, ~0ull}; ALL(w >> 1, 4, "%llu");
    ALL((__builtin_convertvector(f, v4i) + (v4i){0, 1, 2, 3}), 3, "%d"); ALL(__builtin_convertvector(a, v4f) / 8, 4, "%g");
    ALL((v4i)f, 4, "%08x");
    ALL(__builtin_shuffle(a, (v4i){3, 2, 1, 0}), 4, "%d"); ALL(__builtin_shuffle(a, b, (v4i){0, 4, 7, 9}), 4, "%d");
    global += a; more(&global, 7); ALL(global, 4, "%d");
    Point p[2] = {{1, {1, 2, 3, 4}, 5}, {6, {7, 8, 9, 10}, 11}};
    p[1].at += p[0].at; p[0].at = p[1].at; p[0].at[0]++; ALL(p[0].at, 4, "%g");
    printf("%d %d %d %d %d\n", (int)sizeof(v4i), (int)sizeof(v4u), (int)sizeof(Point), p[1].n, (int)_Alignof(v4u));
    v4i (*g)(v4i, v4i) = 0; (void)g;
    v4i sum = {0}; for (int i = 0; i < 1000; i++) sum += (a ^ i) * b; ALL(sum, 4, "%d");
    return 0;
}
