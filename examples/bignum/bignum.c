/* Bignum: whole numbers too big for any machine word, in C, as a C programmer writes them without
 * a library: digits in base 10^9 in an array, the lowest first, and the school methods for adding,
 * subtracting and multiplying them, and for dividing by one digit. The same work as bignum.sf,
 * whose numbers are Surf's own big integers, to compare the two in size and speed: 3000!, the
 * 30000th Fibonacci number, 7 to the 20000th, and pi to 3000 digits (Machin's formula), each
 * shown by its number of digits and the sum of them.
 *
 *   run it:            gcc -o bignum bignum.c && ./bignum
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what bignum.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define FACTORIAL 300
#define FIBONACCI 3000
#define POWER 2000
#define PI_DIGITS 300
#else
#define FACTORIAL 3000
#define FIBONACCI 30000
#define POWER 20000
#define PI_DIGITS 3000
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

#define BASE 1000000000u

/* a number that isn't negative: `len` digits at `d`, room for `cap` */
typedef struct {
    int len, cap;
    uint32_t *d;
} big;

static void reserve(big *a, int n) {
    if (n > a->cap) {
        a->d = realloc(a->d, n * sizeof(uint32_t));
        a->cap = n;
    }
}

static void set(big *a, uint32_t v) {
    reserve(a, 2);
    a->len = 0;
    while (v) {
        a->d[a->len++] = v % BASE;
        v /= BASE;
    }
}

static void copy(big *to, const big *from) {
    reserve(to, from->len);
    memcpy(to->d, from->d, from->len * sizeof(uint32_t));
    to->len = from->len;
}

static void trim(big *a) {
    while (a->len > 0 && a->d[a->len - 1] == 0) a->len--;
}

/* a *= m, for m below BASE */
static void mul_small(big *a, uint32_t m) {
    uint64_t carry = 0;
    for (int i = 0; i < a->len; i++) {
        uint64_t t = (uint64_t)a->d[i] * m + carry;
        a->d[i] = t % BASE;
        carry = t / BASE;
    }
    reserve(a, a->len + 2);
    while (carry) {
        a->d[a->len++] = carry % BASE;
        carry /= BASE;
    }
}

/* r = a + b (r may be a or b) */
static void add(big *r, const big *a, const big *b) {
    int n = a->len > b->len ? a->len : b->len;
    reserve(r, n + 1);
    uint32_t carry = 0;
    for (int i = 0; i < n; i++) {
        uint32_t s = (i < a->len ? a->d[i] : 0) + (i < b->len ? b->d[i] : 0) + carry;
        carry = s >= BASE;
        r->d[i] = carry ? s - BASE : s;
    }
    r->len = n;
    if (carry) r->d[r->len++] = 1;
}

/* a -= b, for a at least b */
static void sub(big *a, const big *b) {
    int32_t borrow = 0;
    for (int i = 0; i < a->len; i++) {
        int32_t s = (int32_t)a->d[i] - (i < b->len ? (int32_t)b->d[i] : 0) - borrow;
        borrow = s < 0;
        a->d[i] = borrow ? s + BASE : s;
    }
    trim(a);
}

/* r = a * b (r neither) */
static void mul(big *r, const big *a, const big *b) {
    int n = a->len + b->len;
    reserve(r, n);
    memset(r->d, 0, n * sizeof(uint32_t));
    for (int i = 0; i < a->len; i++) {
        uint64_t carry = 0, x = a->d[i];
        for (int j = 0; j < b->len; j++) {
            uint64_t t = x * b->d[j] + r->d[i + j] + carry;
            r->d[i + j] = t % BASE;
            carry = t / BASE;
        }
        r->d[i + b->len] = carry;
    }
    r->len = n;
    trim(r);
}

/* a /= m, for m below BASE; gives the remainder */
static uint32_t div_small(big *a, uint32_t m) {
    uint64_t rest = 0;
    for (int i = a->len - 1; i >= 0; i--) {
        uint64_t cur = rest * BASE + a->d[i];
        a->d[i] = cur / m;
        rest = cur % m;
    }
    trim(a);
    return rest;
}

static int is_zero(const big *a) { return a->len == 0; }

/* how many decimal digits, and their sum */
static void shown(const char *what, const big *a) {
    int count = 0, sum = 0;
    for (int i = 0; i < a->len; i++) {
        uint32_t v = a->d[i];
        int k = 0;
        while (k < 9 && (i < a->len - 1 || v)) {
            sum += v % 10;
            v /= 10;
            k++;
        }
        count += k;
    }
    printf("%s: %d digits, adding up to %d\n", what, count, sum);
}

/* 10^n: a 1 followed by n 0s */
static void power_of_ten(big *a, int n) {
    reserve(a, n / 9 + 1);
    memset(a->d, 0, (n / 9 + 1) * sizeof(uint32_t));
    uint32_t top = 1;
    for (int i = 0; i < n % 9; i++) top *= 10;
    a->d[n / 9] = top;
    a->len = n / 9 + 1;
}

/* unit * atan(1/x), by its series: unit/x - unit/(3x^3) + unit/(5x^5) - ... */
static void atan_inverse(big *sum, uint32_t x, const big *unit) {
    big term = {0}, part = {0};
    copy(&term, unit);
    div_small(&term, x);
    copy(sum, &term);
    for (uint32_t k = 1; ; k++) {
        div_small(&term, x * x);
        if (is_zero(&term)) break;
        copy(&part, &term);
        div_small(&part, 2 * k + 1);
        if (k % 2) sub(sum, &part);
        else add(sum, sum, &part);
    }
    free(term.d);
    free(part.d);
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        big f = {0}, a = {0}, b = {0}, c = {0}, p = {0}, base = {0}, t = {0};
        set(&f, 1);
        for (uint32_t i = 2; i <= FACTORIAL; i++) mul_small(&f, i);
        if (show) shown("factorial", &f);

        set(&a, 0);
        set(&b, 1);
        for (int i = 0; i < FIBONACCI; i++) {
            add(&c, &a, &b);
            copy(&a, &b);
            copy(&b, &c);
        }
        if (show) shown("fibonacci", &a);

        set(&p, 1);
        set(&base, 7);
        for (int e = POWER; e > 0; e >>= 1) {
            if (e & 1) {
                mul(&t, &p, &base);
                copy(&p, &t);
            }
            if (e > 1) {
                mul(&t, &base, &base);
                copy(&base, &t);
            }
        }
        if (show) shown("power", &p);

        big unit = {0}, x = {0}, y = {0};
        power_of_ten(&unit, PI_DIGITS + 10);
        atan_inverse(&x, 5, &unit);
        atan_inverse(&y, 239, &unit);
        mul_small(&x, 16);
        mul_small(&y, 4);
        sub(&x, &y);
        for (int i = 0; i < 10; i++) div_small(&x, 10);
        if (show) {
            shown("pi", &x);
            printf("Checksum: %u\n", x.d[0]);
        }
        free(f.d); free(a.d); free(b.d); free(c.d); free(p.d); free(base.d); free(t.d);
        free(unit.d); free(x.d); free(y.d);
    }
    return 0;
}
