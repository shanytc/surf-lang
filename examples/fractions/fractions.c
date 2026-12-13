/* Fractions: exact rational numbers, in C, as a C programmer writes them without a library: big
 * integers in base 10^9 (digits in an array, the lowest first, and a sign), the school methods for
 * adding, subtracting and multiplying them, Knuth's long division, Euclid's algorithm for the
 * greatest common divisor, and each fraction kept reduced the way Python's fractions module keeps
 * it (by the common divisors of the parts it combines). The same work as fractions.sf, whose
 * fractions are Surf's own, to compare the two in size and speed: the Bernoulli numbers up to
 * B(90) by the Akiyama-Tanigawa algorithm, the harmonic number H(1500), and the 400th convergent
 * of e's continued fraction, each shown by the number of digits of its numerator and denominator
 * and their sums.
 *
 *   run it:            gcc -o fractions fractions.c && ./fractions
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what fractions.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define BERNOULLI 30
#define HARMONIC 200
#define E_TERMS 60
#else
#define BERNOULLI 90
#define HARMONIC 1500
#define E_TERMS 400
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

#define BASE 1000000000u

/* ---------------------------------------------------------------- big integers */

typedef struct {
    uint32_t *d;
    int len, cap, neg;
} big;

static void reserve(big *a, int n) {
    if (a->cap < n) {
        a->d = realloc(a->d, (size_t)n * sizeof(uint32_t));
        a->cap = n;
    }
}

static void trim(big *a) {
    while (a->len > 0 && a->d[a->len - 1] == 0) a->len--;
    if (a->len == 0) a->neg = 0;
}

static big make(long long v) {
    big a = {0};
    unsigned long long m = v < 0 ? 0 - (unsigned long long)v : (unsigned long long)v;
    reserve(&a, 3);
    while (m > 0) {
        a.d[a.len++] = (uint32_t)(m % BASE);
        m /= BASE;
    }
    a.neg = v < 0;
    return a;
}

static big dup(const big *a) {
    big r = {0};
    reserve(&r, a->len > 0 ? a->len : 1);
    memcpy(r.d, a->d, (size_t)a->len * sizeof(uint32_t));
    r.len = a->len;
    r.neg = a->neg;
    return r;
}

static void drop(big *a) {
    free(a->d);
    a->d = NULL;
    a->len = a->cap = 0;
}

static int is_one(const big *a) { return a->len == 1 && a->d[0] == 1 && !a->neg; }

static int cmp_mag(const big *a, const big *b) {
    if (a->len != b->len) return a->len < b->len ? -1 : 1;
    for (int i = a->len - 1; i >= 0; i--)
        if (a->d[i] != b->d[i]) return a->d[i] < b->d[i] ? -1 : 1;
    return 0;
}

/* |a| + |b| */
static big add_mag(const big *a, const big *b) {
    const big *x = a->len >= b->len ? a : b, *y = a->len >= b->len ? b : a;
    big r = {0};
    reserve(&r, x->len + 1);
    uint32_t carry = 0;
    for (int i = 0; i < x->len; i++) {
        uint32_t s = x->d[i] + (i < y->len ? y->d[i] : 0) + carry;
        carry = s >= BASE;
        r.d[i] = carry ? s - BASE : s;
    }
    r.len = x->len;
    if (carry) r.d[r.len++] = 1;
    return r;
}

/* |a| - |b|, for |a| at least |b| */
static big sub_mag(const big *a, const big *b) {
    big r = {0};
    reserve(&r, a->len > 0 ? a->len : 1);
    int borrow = 0;
    for (int i = 0; i < a->len; i++) {
        int64_t s = (int64_t)a->d[i] - (i < b->len ? b->d[i] : 0) - borrow;
        borrow = s < 0;
        r.d[i] = (uint32_t)(borrow ? s + BASE : s);
    }
    r.len = a->len;
    trim(&r);
    return r;
}

/* a + b, or a - b if `minus` */
static big add(const big *a, const big *b, int minus) {
    int bneg = minus ? !b->neg && b->len > 0 : b->neg;
    big r;
    if (a->neg == bneg) {
        r = add_mag(a, b);
        r.neg = a->neg;
    } else if (cmp_mag(a, b) >= 0) {
        r = sub_mag(a, b);
        r.neg = a->neg;
    } else {
        r = sub_mag(b, a);
        r.neg = bneg;
    }
    trim(&r);
    return r;
}

static big mul(const big *a, const big *b) {
    big r = {0};
    reserve(&r, a->len + b->len + 1);
    memset(r.d, 0, (size_t)(a->len + b->len + 1) * sizeof(uint32_t));
    for (int i = 0; i < a->len; i++) {
        uint64_t carry = 0;
        for (int j = 0; j < b->len; j++) {
            uint64_t t = (uint64_t)a->d[i] * b->d[j] + r.d[i + j] + carry;
            r.d[i + j] = (uint32_t)(t % BASE);
            carry = t / BASE;
        }
        r.d[i + b->len] += (uint32_t)carry;
    }
    r.len = a->len + b->len;
    r.neg = a->neg != b->neg;
    trim(&r);
    return r;
}

/* |a| times a digit, in place */
static void mul_small(big *a, uint32_t m) {
    uint64_t carry = 0;
    for (int i = 0; i < a->len; i++) {
        uint64_t t = (uint64_t)a->d[i] * m + carry;
        a->d[i] = (uint32_t)(t % BASE);
        carry = t / BASE;
    }
    if (carry) {
        reserve(a, a->len + 1);
        a->d[a->len++] = (uint32_t)carry;
    }
}

/* |a| divided by a digit, in place; gives the remainder */
static uint32_t div_small(big *a, uint32_t m) {
    uint64_t rest = 0;
    for (int i = a->len - 1; i >= 0; i--) {
        uint64_t cur = rest * BASE + a->d[i];
        a->d[i] = (uint32_t)(cur / m);
        rest = cur % m;
    }
    trim(a);
    return (uint32_t)rest;
}

/* q = a / b and r = a % b, toward 0 (r with a's sign), by Knuth's long division */
static void divmod(big *q, big *r, const big *a, const big *b) {
    int qneg = a->neg != b->neg, rneg = a->neg;
    if (cmp_mag(a, b) < 0) {
        *q = make(0);
        *r = dup(a);
        return;
    }
    if (b->len == 1) {
        *q = dup(a);
        uint32_t rest = div_small(q, b->d[0]);
        *r = make(rest);
        q->neg = q->len > 0 && qneg;
        r->neg = r->len > 0 && rneg;
        return;
    }
    int n = b->len, m = a->len - n;
    /* both times f, so the divisor's top digit is at least half the base */
    uint32_t f = BASE / (b->d[n - 1] + 1);
    big u = dup(a), v = dup(b);
    reserve(&u, a->len + 1);
    u.d[a->len] = 0;
    mul_small(&u, f);
    if (u.len == a->len) u.d[u.len++] = 0;
    mul_small(&v, f);
    big quot = {0};
    reserve(&quot, m + 1);
    quot.len = m + 1;
    for (int j = m; j >= 0; j--) {
        uint64_t top = (uint64_t)u.d[j + n] * BASE + u.d[j + n - 1];
        uint64_t qhat = top / v.d[n - 1], rhat = top % v.d[n - 1];
        while (qhat >= BASE || qhat * v.d[n - 2] > rhat * BASE + u.d[j + n - 2]) {
            qhat--;
            rhat += v.d[n - 1];
            if (rhat >= BASE) break;
        }
        /* what's left: u less qhat times v, at j */
        uint64_t carry = 0;
        int64_t borrow = 0;
        for (int i = 0; i < n; i++) {
            uint64_t p = qhat * v.d[i] + carry;
            carry = p / BASE;
            int64_t s = (int64_t)u.d[i + j] - (int64_t)(p % BASE) - borrow;
            borrow = s < 0;
            u.d[i + j] = (uint32_t)(borrow ? s + BASE : s);
        }
        int64_t t = (int64_t)u.d[j + n] - (int64_t)carry - borrow;
        if (t < 0) {
            /* one too many: v added back */
            qhat--;
            uint32_t c = 0;
            for (int i = 0; i < n; i++) {
                uint32_t s = u.d[i + j] + v.d[i] + c;
                c = s >= BASE;
                u.d[i + j] = c ? s - BASE : s;
            }
            t += c;
        }
        u.d[j + n] = (uint32_t)t;
        quot.d[j] = (uint32_t)qhat;
    }
    trim(&quot);
    quot.neg = quot.len > 0 && qneg;
    /* the remainder: u's low digits, divided back */
    u.len = n;
    trim(&u);
    div_small(&u, f);
    u.neg = u.len > 0 && rneg;
    drop(&v);
    *q = quot;
    *r = u;
}

static big quotient(const big *a, const big *b) {
    big q, r;
    divmod(&q, &r, a, b);
    drop(&r);
    return q;
}

/* the greatest common divisor of |a| and |b|, by Euclid's algorithm */
static big gcd(const big *a, const big *b) {
    big x = dup(a), y = dup(b);
    x.neg = y.neg = 0;
    while (y.len > 0) {
        big q, r;
        divmod(&q, &r, &x, &y);
        drop(&q);
        drop(&x);
        x = y;
        y = r;
    }
    drop(&y);
    return x;
}

/* ---------------------------------------------------------------- fractions */

typedef struct {
    big n, d;
} frac;

static frac whole(long long v) {
    frac f = {make(v), make(1)};
    return f;
}

static void frac_drop(frac *f) {
    drop(&f->n);
    drop(&f->d);
}

/* a/b reduced, its sign on top */
static frac frac_make(big a, big b) {
    big g = gcd(&a, &b);
    if (!is_one(&g)) {
        big x = quotient(&a, &g), y = quotient(&b, &g);
        drop(&a);
        drop(&b);
        a = x;
        b = y;
    }
    drop(&g);
    if (b.neg) {
        b.neg = 0;
        a.neg = a.len > 0 && !a.neg;
    }
    frac f = {a, b};
    return f;
}

/* a + b, or a - b if `minus`, as Python's: by the common divisor of the denominators first */
static frac frac_add(const frac *a, const frac *b, int minus) {
    big nb = dup(&b->n);
    if (minus) nb.neg = nb.len > 0 && !nb.neg;
    big g = gcd(&a->d, &b->d);
    frac r;
    if (is_one(&g)) {
        big x = mul(&a->n, &b->d), y = mul(&nb, &a->d);
        r.n = add(&x, &y, 0);
        r.d = mul(&a->d, &b->d);
        drop(&x);
        drop(&y);
    } else {
        big s = quotient(&a->d, &g), bd = quotient(&b->d, &g);
        big x = mul(&a->n, &bd), y = mul(&nb, &s);
        big t = add(&x, &y, 0);
        big g2 = gcd(&t, &g);
        if (is_one(&g2)) {
            r.n = t;
            r.d = mul(&s, &b->d);
        } else {
            r.n = quotient(&t, &g2);
            big bd2 = quotient(&b->d, &g2);
            r.d = mul(&s, &bd2);
            drop(&bd2);
            drop(&t);
        }
        drop(&g2);
        drop(&s);
        drop(&bd);
        drop(&x);
        drop(&y);
    }
    drop(&g);
    drop(&nb);
    return r;
}

/* a * b, as Python's: each numerator and the other's denominator reduced first */
static frac frac_mul(const frac *a, const frac *b) {
    big na = dup(&a->n), da = dup(&a->d), nb = dup(&b->n), db = dup(&b->d);
    big g1 = gcd(&na, &db);
    if (!is_one(&g1)) {
        big x = quotient(&na, &g1), y = quotient(&db, &g1);
        drop(&na);
        drop(&db);
        na = x;
        db = y;
    }
    big g2 = gcd(&nb, &da);
    if (!is_one(&g2)) {
        big x = quotient(&nb, &g2), y = quotient(&da, &g2);
        drop(&nb);
        drop(&da);
        nb = x;
        da = y;
    }
    frac r;
    r.n = mul(&na, &nb);
    r.d = r.n.len == 0 ? make(1) : mul(&da, &db);
    drop(&g1);
    drop(&g2);
    drop(&na);
    drop(&da);
    drop(&nb);
    drop(&db);
    return r;
}

/* a / b, as Python's */
static frac frac_div(const frac *a, const frac *b) {
    big na = dup(&a->n), da = dup(&a->d), nb = dup(&b->n), db = dup(&b->d);
    big g1 = gcd(&na, &nb);
    if (!is_one(&g1)) {
        big x = quotient(&na, &g1), y = quotient(&nb, &g1);
        drop(&na);
        drop(&nb);
        na = x;
        nb = y;
    }
    big g2 = gcd(&db, &da);
    if (!is_one(&g2)) {
        big x = quotient(&da, &g2), y = quotient(&db, &g2);
        drop(&da);
        drop(&db);
        da = x;
        db = y;
    }
    frac r;
    r.n = mul(&na, &db);
    if (r.n.len == 0) {
        r.d = make(1);
    } else {
        r.d = mul(&nb, &da);
        if (r.d.neg) {
            r.d.neg = 0;
            r.n.neg = !r.n.neg;
        }
    }
    drop(&g1);
    drop(&g2);
    drop(&na);
    drop(&da);
    drop(&nb);
    drop(&db);
    return r;
}

/* ---------------------------------------------------------------- the work */

/* the number of decimal digits of |a| and their sum, written into `out` */
static void digits(const big *a, char *out) {
    int count = 0, sum = 0;
    for (int i = 0; i < a->len; i++) {
        uint32_t v = a->d[i];
        int k = 0;
        while (v > 0) {
            sum += v % 10;
            v /= 10;
            k++;
        }
        count += i == a->len - 1 ? k : 9;
    }
    if (a->len == 0) count = 1;
    sprintf(out, "%d digits adding up to %d", count, sum);
}

static void shown(const char *what, const frac *f) {
    char top[64], bottom[64];
    digits(&f->n, top);
    digits(&f->d, bottom);
    printf("%s: %s over %s\n", what, top, bottom);
}

/* B(0) to B(n) (B(1) is +1/2 this way): for each m, a row of n + 1 values worked back to its first */
static frac bernoulli(int n) {
    frac row[BERNOULLI + 1];
    frac b = whole(1);
    for (int m = 0; m <= n; m++) {
        row[m] = frac_make(make(1), make(m + 1));
        for (int j = m; j >= 1; j--) {
            frac diff = frac_add(&row[j - 1], &row[j], 1);
            frac times = whole(j);
            frac_drop(&row[j - 1]);
            row[j - 1] = frac_mul(&diff, &times);
            frac_drop(&diff);
            frac_drop(&times);
        }
        frac_drop(&b);
        b.n = dup(&row[0].n);
        b.d = dup(&row[0].d);
    }
    for (int m = 0; m <= n; m++) frac_drop(&row[m]);
    return b;
}

/* 1 + 1/2 + 1/3 + ... + 1/n */
static frac harmonic(int n) {
    frac h = whole(0);
    for (int k = 1; k <= n; k++) {
        frac term = frac_make(make(1), make(k));
        frac sum = frac_add(&h, &term, 0);
        frac_drop(&h);
        frac_drop(&term);
        h = sum;
    }
    return h;
}

/* e's continued fraction's term k: 2, then 1, 2k, 1 for each k */
static int e_term(int k) {
    if (k == 0) return 2;
    return k % 3 == 2 ? 2 * (k + 1) / 3 : 1;
}

/* [2; 1, 2, 1, 1, 4, 1, 1, 6, ...] to `terms` terms, worked out from the last one back */
static frac e_convergent(int terms) {
    frac x = whole(e_term(terms - 1));
    for (int k = terms - 2; k >= 0; k--) {
        frac one = whole(1), a = whole(e_term(k));
        frac inverse = frac_div(&one, &x);
        frac next = frac_add(&a, &inverse, 0);
        frac_drop(&one);
        frac_drop(&a);
        frac_drop(&inverse);
        frac_drop(&x);
        x = next;
    }
    return x;
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        frac b = bernoulli(BERNOULLI);
        frac h = harmonic(HARMONIC);
        frac e = e_convergent(E_TERMS);
        if (show) {
            char what[64];
            sprintf(what, "B(%d)", BERNOULLI);
            shown(what, &b);
            sprintf(what, "H(%d)", HARMONIC);
            shown(what, &h);
            sprintf(what, "e to %d terms", E_TERMS);
            shown(what, &e);
            big s1 = add(&b.n, &h.n, 0);
            big s2 = add(&s1, &e.n, 0);
            uint32_t rest = div_small(&s2, 1000000007u);
            printf("Checksum: %s%u\n", s2.neg && rest ? "-" : "", rest);
            drop(&s1);
            drop(&s2);
        }
        frac_drop(&b);
        frac_drop(&h);
        frac_drop(&e);
    }
    return 0;
}
