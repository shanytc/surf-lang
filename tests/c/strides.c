// Sums over records by a test, with memory that can't be read right before the first record and right after the last
#include <stdio.h>
#include <string.h>
#include <windows.h>

typedef struct { long long id, price; int customer, quantity; long long a[4]; int region, status, house, flags; } Order; // 72
typedef struct { int status, price; } Two;
typedef struct { int price[5]; int status; int after; } Late;       // (one read lies past the test's)
typedef struct { unsigned char kind; short n; long long w; } Mixed;
typedef struct { int status; char gap[5000]; int price; } Wide;     // (further than a page)

static char *page(size_t bytes, int at_end, size_t *room) {
    size_t whole = (bytes + 4095) & ~(size_t)4095;
    char *p = VirtualAlloc(NULL, whole + 8192, MEM_RESERVE, PAGE_NOACCESS);
    VirtualAlloc(p + 4096, whole, MEM_COMMIT, PAGE_READWRITE);
    *room = whole;
    return p + 4096 + (at_end ? whole - bytes : 0);
}
static long long worth(const Order *o, int n, int s) { long long t = 0; for (int i = 0; i < n; i++) if (o[i].status == s) t += o[i].price * o[i].quantity; return t; }
static long long down(const Order *o, int n, int s) { long long t = 0; for (int i = n - 1; i >= 0; i--) if (o[i].status == s) t += o[i].price; return t; }
static long long others(const Order *o, int n, int s) { long long t = 0; for (int i = 0; i < n; i++) if (o[i].status != s) t -= o[i].quantity; return t; }
static long long every_third(const Order *o, int n, int s) { long long t = 0; for (int i = 0; i < n; i += 3) if (o[i].status == s) t += o[i].id; return t; }
static int two(const Two *o, int n, int s) { int t = 0; for (int i = 0; i < n; i++) if (o[i].status == s) t ^= o[i].price; return t; }
static int late(const Late *o, int n, int s) { int t = 0; for (int i = 0; i < n; i++) if (o[i].status == s) t += o[i].after; return t; }
static long long mixed(const Mixed *o, long long n, int k) { long long t = 0; for (long long i = 0; i < n; i++) if (o[i].kind == k) t += o[i].w * o[i].n; return t; }
static int wide(const Wide *o, int n, int s) { int t = 0; for (int i = 0; i < n; i++) if (o[i].status == s) t += o[i].price; return t; }
// (ends early, the address moved in two ways, and through a pointer that may be to nothing)
static long long until(const Order *o, int n, int s, int stop) { long long t = 0; for (int i = 0; i < n; i++) { if (o[i].region == stop) break; if (o[i].status == s) t += o[i].price; } return t; }
static long long skips(const Order *o, int n, int s) { long long t = 0; for (int i = 0; i < n; i++) { if (o[i].status == s) { t += o[i].price; i++; } } return t; }
static long long through(const Order *const *o, int n, int s) { long long t = 0; for (int i = 0; i < n; i++) if (o[i] != NULL) t += o[i]->price; return t + s; }
static long long rows(const Order *o, int n, int m) { long long t = 0; for (int r = 0; r < n; r++) for (int c = 0; c < m; c++) if (o[r * m + c].status == r % 4) t += o[r * m + c].quantity; return t; }

static unsigned seed = 1;
static int next(void) { seed = seed * 1103515245u + 12345u; return (int)(seed >> 16 & 32767); }

int main(void) {
    static const int counts[] = {0, 1, 2, 3, 4, 5, 7, 8, 56, 57, 113, 1000};
    for (int end = 0; end < 2; end++) for (int c = 0; c < 12; c++) {
        int n = counts[c]; size_t room;
        Order *o = (Order *)page(n * sizeof *o + !n, end && n, &room);
        for (int i = 0; i < n; i++) o[i] = (Order){.id = i, .price = next(), .quantity = next() & 15, .region = next() & 63, .status = next() & 3};
        printf("%d %d: %lld %lld %lld %lld %lld %lld", end, n, worth(o, n, 2), down(o, n, 1), others(o, n, 0), every_third(o, n, 3), until(o, n, 1, 9), skips(o, n, 2));
        printf(" %lld", n >= 56 ? rows(o, n / 7, 7) : -1);
        Two *t = (Two *)page(n * sizeof *t + !n, end && n, &room);
        for (int i = 0; i < n; i++) t[i] = (Two){next() & 1, next()};
        Late *l = (Late *)page(n * sizeof *l + !n, end && n, &room);
        for (int i = 0; i < n; i++) { l[i].status = next() & 1; l[i].after = next(); }
        Mixed *m = (Mixed *)page(n * sizeof *m + !n, end && n, &room);
        for (int i = 0; i < n; i++) m[i] = (Mixed){(unsigned char)(next() & 1), (short)(next() - 16000), next()};
        printf(" %d %d %lld", two(t, n, 1), late(l, n, 1), mixed(m, n, 1));
        int few = n > 8 ? 8 : n;
        Wide *w = (Wide *)page(few * sizeof *w + !few, end && few, &room);
        for (int i = 0; i < few; i++) { w[i].status = next() & 1; w[i].price = next(); }
        const Order *all[1000];
        for (int i = 0; i < n; i++) all[i] = i % 3 ? &o[i] : NULL;
        printf(" %d %lld\n", wide(w, few, 1), through(all, n, 5));
    }
    return 0;
}
