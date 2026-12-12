// Decimals: the same work as decimals.sf, with decimals written by hand in C: a coefficient of at
// most 28 digits (three 32-bit digits), an exponent and a sign; every result the exact one rounded
// once to 28 digits, half to even, as Python's decimals are (and printed as Python prints them).
//
//   gcc -O2 decimals.c -o decimals
//
// What it prints must be exactly what decimals.sf's does (tests/demos.rs checks it, with DEMO
// defined: the same work, smaller).

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#ifdef DEMO
#define LOANS 30
#define HARMONIC 3000
#else
#define LOANS 1500
#define HARMONIC 150000
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

typedef struct {
    uint32_t c[3];
    int exponent;
    int negative;
} dec;

// 10^k for k from 0 to 28, the lowest 32 bits first
static const uint32_t TENS[29][3] = {
    {1, 0, 0}, {10, 0, 0}, {100, 0, 0}, {1000, 0, 0}, {10000, 0, 0}, {100000, 0, 0}, {1000000, 0, 0},
    {10000000, 0, 0}, {100000000, 0, 0}, {1000000000, 0, 0}, {1410065408, 2, 0}, {1215752192, 23, 0},
    {3567587328u, 232, 0}, {1316134912, 2328, 0}, {276447232, 23283, 0}, {2764472320u, 232830, 0},
    {1874919424, 2328306, 0}, {1569325056, 23283064, 0}, {2808348672u, 232830643, 0},
    {2313682944u, 2328306436u, 0}, {1661992960, 1808227885, 5}, {3735027712u, 902409669, 54},
    {2990538752u, 434162106, 542}, {4135583744u, 46653770, 5421}, {2701131776u, 466537709, 54210},
    {1241513984, 370409800, 542101}, {3825205248u, 3704098002u, 5421010},
    {3892314112u, 2681241660u, 54210108}, {268435456, 1042612833, 542101086},
};

static int bit_length(uint32_t x) {
    return x ? 32 - __builtin_clz(x) : 0;
}

// whether the three digits at `c` are below 10^k
static int below(const uint32_t *c, int k) {
    if (c[2] != TENS[k][2]) return c[2] < TENS[k][2];
    if (c[1] != TENS[k][1]) return c[1] < TENS[k][1];
    return c[0] < TENS[k][0];
}

// how many decimal digits (1 for 0)
static int digits(const uint32_t *c) {
    int bits = c[2] ? 64 + bit_length(c[2]) : c[1] ? 32 + bit_length(c[1]) : bit_length(c[0]);
    if (bits == 0) return 1;
    int d = (((bits - 1) * 1233) >> 12) + 1;
    while (d < 28 && !below(c, d)) d++;
    return d;
}

static int is_zero(dec d) {
    return (d.c[0] | d.c[1] | d.c[2]) == 0;
}

// w (n digits) times 10^k: how many digits then
static int scale(uint32_t *w, int n, int k) {
    while (k > 0 && n > 0) {
        int step = k > 9 ? 9 : k;
        uint64_t carry = 0;
        for (int i = 0; i < n; i++) {
            uint64_t t = (uint64_t)w[i] * TENS[step][0] + carry;
            w[i] = (uint32_t)t;
            carry = t >> 32;
        }
        if (carry) w[n++] = (uint32_t)carry;
        k -= step;
    }
    return n;
}

// w (n digits) divided by 10^k, in place: what's dropped to `last` (its top digit) and `sticky`
static void drop(uint32_t *w, int n, int k, int *last, int *sticky) {
    if (k <= 0) return;
    if (k > 90) {
        int any = 0;
        for (int i = 0; i < n; i++) {
            any |= w[i] != 0;
            w[i] = 0;
        }
        *sticky = *sticky || *last || any;
        *last = 0;
        return;
    }
    // (nine digits at a time: of all but the last nine or fewer, only whether any isn't 0)
    int any = *sticky || *last;
    while (k > 0) {
        int step = k > 9 ? 9 : k;
        uint32_t d = TENS[step][0];
        uint64_t rest = 0;
        for (int i = n - 1; i >= 0; i--) {
            uint64_t cur = (rest << 32) | w[i];
            w[i] = (uint32_t)(cur / d);
            rest = cur % d;
        }
        k -= step;
        if (k > 0) {
            any |= rest != 0;
            continue;
        }
        uint32_t unit = TENS[step - 1][0];
        uint32_t top = (uint32_t)rest / unit;
        *sticky = any || (uint32_t)rest != top * unit;
        *last = (int)top;
    }
}

static void increment(uint32_t *w) {
    for (int i = 0; i < 8; i++)
        if (++w[i] != 0) return;
}

static dec zero(int exponent, int negative) {
    if (exponent < -1000026) exponent = -1000026;
    if (exponent > 999999) exponent = 999999;
    dec d = {{0, 0, 0}, exponent, negative};
    return d;
}

// w (at most 28 digits) rounded up by what was dropped from it, half to even
static dec finish(uint32_t *w, int exponent, int negative, int last, int sticky) {
    if (exponent < -1000026) {
        drop(w, 4, -1000026 - exponent, &last, &sticky);
        exponent = -1000026;
    }
    if (last > 5 || (last == 5 && (sticky || (w[0] & 1)))) {
        increment(w);
        if (w[0] == TENS[28][0] && w[1] == TENS[28][1] && w[2] == TENS[28][2]) {
            memcpy(w, TENS[27], 12);
            exponent++;
        }
    }
    if ((w[0] | w[1] | w[2]) == 0) return zero(exponent, negative);
    dec d = {{w[0], w[1], w[2]}, exponent, negative};
    return d;
}

// w (n digits, at least 4 to read, those past n 0) times 10^exponent, rounded to 28 digits
static dec fit(uint32_t *w, int n, int exponent, int negative) {
    while (n > 0 && w[n - 1] == 0) n--;
    if (n <= 3 && w[3] == 0 && exponent >= -999999 && exponent <= 999972 && (n < 3 || below(w, 28))) {
        dec d = {{w[0], w[1], w[2]}, exponent, negative};
        return d;
    }
    int last = 0, sticky = 0;
    if (n > 0) {
        int bits = 32 * (n - 1) + bit_length(w[n - 1]);
        int least = exponent + (((bits - 1) * 1233) >> 12) + 1 - 28;
        if (least < -1000026) least = -1000026;
        if (least > exponent) {
            drop(w, n, least - exponent, &last, &sticky);
            exponent = least;
        }
        while (w[3] != 0 || !below(w, 28)) {
            drop(w, 4, 1, &last, &sticky);
            exponent++;
        }
    }
    return finish(w, exponent, negative, last, sticky);
}

static dec from_int(int64_t v) {
    uint64_t m = v < 0 ? 0 - (uint64_t)v : (uint64_t)v;
    dec d = {{(uint32_t)m, (uint32_t)(m >> 32), 0}, 0, v < 0};
    return d;
}

// how many 32-bit digits, without the 0s at the top
static int limbs(dec d, uint32_t *w) {
    w[0] = d.c[0];
    w[1] = d.c[1];
    w[2] = d.c[2];
    return d.c[2] ? 3 : d.c[1] ? 2 : d.c[0] ? 1 : 0;
}

static int cmp_limbs(const uint32_t *x, const uint32_t *y, int n) {
    for (int i = n - 1; i >= 0; i--)
        if (x[i] != y[i]) return x[i] < y[i] ? -1 : 1;
    return 0;
}

// a + b, b's sign `negative`: Python's way, the exact sum rounded once
static dec add(dec a, dec b, int negative) {
    // (the same exponent, the usual case: added, if it stays within 28 digits, or the smaller
    // taken from the bigger)
    if (a.exponent == b.exponent && a.exponent <= 999972) {
        if (a.negative == negative) {
            uint64_t lo = (uint64_t)a.c[0] + b.c[0];
            uint64_t mid = (uint64_t)a.c[1] + b.c[1] + (lo >> 32);
            uint32_t hi = a.c[2] + b.c[2] + (uint32_t)(mid >> 32);
            if (hi < TENS[28][2]) {
                dec d = {{(uint32_t)lo, (uint32_t)mid, hi}, a.exponent, negative};
                return d;
            }
        } else {
            int c = a.c[2] != b.c[2] ? (a.c[2] < b.c[2] ? -1 : 1) : a.c[1] != b.c[1] ? (a.c[1] < b.c[1] ? -1 : 1) : a.c[0] != b.c[0] ? (a.c[0] < b.c[0] ? -1 : 1) : 0;
            if (c != 0) {
                const uint32_t *x = c > 0 ? a.c : b.c, *y = c > 0 ? b.c : a.c;
                uint64_t lo = (uint64_t)x[0] - y[0];
                uint64_t mid = (uint64_t)x[1] - y[1] - ((lo >> 32) & 1);
                uint32_t hi = x[2] - y[2] - (uint32_t)((mid >> 32) & 1);
                dec d = {{(uint32_t)lo, (uint32_t)mid, hi}, a.exponent, c > 0 ? a.negative : negative};
                return d;
            }
        }
    }
    int az = is_zero(a), bz = is_zero(b);
    int exponent = a.exponent < b.exponent ? a.exponent : b.exponent;
    uint32_t w[8] = {0}, v[8] = {0};
    if (az && bz) return zero(exponent, a.negative && negative);
    if (az || bz) {
        dec d = az ? b : a;
        int sign = az ? negative : a.negative;
        if (exponent < d.exponent - 29) exponent = d.exponent - 29;
        int n = scale(w, limbs(d, w), d.exponent - exponent);
        return fit(w, n, exponent, sign);
    }
    dec t = a, s = b;
    int tneg = a.negative, sneg = negative;
    if (a.exponent < b.exponent) {
        t = b;
        tneg = negative;
        s = a;
        sneg = a.negative;
    }
    int nt = limbs(t, w), ns = limbs(s, v);
    int se = s.exponent;
    int td = digits(t.c);
    int floor = t.exponent + (td - 30 < -1 ? td - 30 : -1);
    if (digits(s.c) + se - 1 < floor) {
        v[0] = 1;
        v[1] = v[2] = 0;
        ns = 1;
        se = floor;
    }
    nt = scale(w, nt, t.exponent - se);
    int n = nt > ns ? nt : ns;
    int sign = tneg;
    if (tneg == sneg) {
        uint64_t carry = 0;
        for (int i = 0; i < n; i++) {
            uint64_t x = (uint64_t)w[i] + v[i] + carry;
            w[i] = (uint32_t)x;
            carry = x >> 32;
        }
        w[n++] = (uint32_t)carry;
    } else {
        int c = cmp_limbs(w, v, n);
        if (c == 0) return zero(exponent, 0);
        uint32_t *big = c > 0 ? w : v, *small = c > 0 ? v : w;
        uint64_t borrow = 0;
        for (int i = 0; i < n; i++) {
            uint64_t x = (uint64_t)big[i] - small[i] - borrow;
            w[i] = (uint32_t)x;
            borrow = (x >> 32) & 1;
        }
        if (c < 0) sign = sneg;
    }
    return fit(w, n, se, sign);
}

static dec mul(dec a, dec b) {
    uint32_t w[8] = {0}, x[4], y[4];
    int nx = limbs(a, x), ny = limbs(b, y);
    for (int j = 0; j < ny; j++) {
        uint64_t carry = 0;
        for (int i = 0; i < nx; i++) {
            uint64_t t = (uint64_t)x[i] * y[j] + w[i + j] + carry;
            w[i + j] = (uint32_t)t;
            carry = t >> 32;
        }
        w[j + nx] = (uint32_t)carry;
    }
    return fit(w, nx + ny, a.exponent + b.exponent, a.negative != b.negative);
}

static int mod5(const uint32_t *w, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += (int)(w[i] >> 16) + (int)(w[i] & 65535);
    return s % 5;
}

// q = u / v (nv >= 2 digits, u at least v), Knuth's algorithm D: whether anything is left over
static int divide_long(uint32_t *q, const uint32_t *u, int nu, const uint32_t *v, int nv) {
    uint32_t un[10] = {0}, vn[4] = {0};
    int s = 32 - bit_length(v[nv - 1]);
    if (s > 0) {
        for (int k = nv - 1; k > 0; k--) vn[k] = (v[k] << s) | (v[k - 1] >> (32 - s));
        vn[0] = v[0] << s;
        un[nu] = u[nu - 1] >> (32 - s);
        for (int k = nu - 1; k > 0; k--) un[k] = (u[k] << s) | (u[k - 1] >> (32 - s));
        un[0] = u[0] << s;
    } else {
        memcpy(vn, v, nv * 4);
        memcpy(un, u, nu * 4);
    }
    for (int j = nu - nv; j >= 0; j--) {
        uint64_t top = ((uint64_t)un[j + nv] << 32) | un[j + nv - 1];
        uint64_t qhat = top / vn[nv - 1], rhat = top % vn[nv - 1];
        while (qhat > 0xFFFFFFFFu || qhat * vn[nv - 2] > ((rhat << 32) | un[j + nv - 2])) {
            qhat--;
            rhat += vn[nv - 1];
            if (rhat > 0xFFFFFFFFu) break;
        }
        int64_t borrow = 0;
        uint64_t carry = 0;
        for (int i = 0; i < nv; i++) {
            uint64_t p = qhat * vn[i] + carry;
            carry = p >> 32;
            int64_t t = (int64_t)un[i + j] - borrow - (int64_t)(uint32_t)p;
            un[i + j] = (uint32_t)t;
            borrow = t < 0;
        }
        int64_t t = (int64_t)un[j + nv] - borrow - (int64_t)carry;
        un[j + nv] = (uint32_t)t;
        if (t < 0) {
            qhat--;
            uint64_t c = 0;
            for (int i = 0; i < nv; i++) {
                uint64_t x = (uint64_t)un[i + j] + vn[i] + c;
                un[i + j] = (uint32_t)x;
                c = x >> 32;
            }
            un[j + nv] += (uint32_t)c;
        }
        q[j] = (uint32_t)qhat;
    }
    for (int i = 0; i < nv; i++)
        if (un[i]) return 1;
    return 0;
}

// a / b: Python's way, 29 or 30 digits worked out then rounded; when exact, the 0s at its end
// taken off back toward the exponent a / b would have
static dec divide(dec a, dec b) {
    int negative = a.negative != b.negative;
    if (is_zero(b)) {
        fprintf(stderr, "error: division by zero\n");
        return zero(0, negative);
    }
    if (is_zero(a)) return zero(a.exponent - b.exponent, negative);
    int shift = digits(b.c) - digits(a.c) + 29;
    int exponent = a.exponent - b.exponent - shift;
    uint32_t u[8] = {0}, v[4] = {0}, q[8] = {0};
    int nu = scale(u, limbs(a, u), shift);
    int nv = limbs(b, v);
    int inexact;
    if (nv == 1) {
        uint64_t rest = 0;
        for (int i = nu - 1; i >= 0; i--) {
            uint64_t cur = (rest << 32) | u[i];
            q[i] = (uint32_t)(cur / v[0]);
            rest = cur % v[0];
        }
        inexact = rest != 0;
    } else {
        inexact = divide_long(q, u, nu, v, nv);
    }
    int nq = nu;
    while (nq > 0 && q[nq - 1] == 0) nq--;
    if (inexact) {
        if (mod5(q, nq) == 0) increment(q);
    } else {
        // (nine 0s at a time while there are, then one)
        int ideal = a.exponent - b.exponent;
        for (int step = 9; step >= 1; step -= 8) {
            while (exponent + step <= ideal) {
                uint64_t rest = 0;
                uint32_t t[8];
                for (int i = nq - 1; i >= 0; i--) {
                    uint64_t cur = (rest << 32) | q[i];
                    t[i] = (uint32_t)(cur / TENS[step][0]);
                    rest = cur % TENS[step][0];
                }
                if (rest) break;
                memcpy(q, t, nq * 4);
                exponent += step;
            }
        }
    }
    return fit(q, nq, exponent, negative);
}

// d with exponent `exponent` (higher than its own), rounded half to even
static dec quantize(dec d, int exponent) {
    if (d.exponent >= exponent) {
        uint32_t w[8] = {0};
        scale(w, limbs(d, w), d.exponent - exponent);
        dec r = {{w[0], w[1], w[2]}, exponent, d.negative};
        return r;
    }
    uint32_t w[4] = {0};
    limbs(d, w);
    int last = 0, sticky = 0;
    drop(w, 4, exponent - d.exponent, &last, &sticky);
    if (last > 5 || (last == 5 && (sticky || (w[0] & 1)))) increment(w);
    dec r = {{w[0], w[1], w[2]}, exponent, d.negative};
    return r;
}

static int cmp(dec a, dec b) {
    int az = is_zero(a), bz = is_zero(b);
    if (az || bz) {
        if (az && bz) return 0;
        if (az) return b.negative ? 1 : -1;
        return a.negative ? -1 : 1;
    }
    if (a.negative != b.negative) return a.negative ? -1 : 1;
    int c;
    int ta = a.exponent + digits(a.c), tb = b.exponent + digits(b.c);
    if (ta != tb) {
        c = ta < tb ? -1 : 1;
    } else {
        uint32_t x[8] = {0}, y[8] = {0};
        int nx = limbs(a, x), ny = limbs(b, y);
        if (a.exponent > b.exponent) scale(x, nx, a.exponent - b.exponent);
        else scale(y, ny, b.exponent - a.exponent);
        c = cmp_limbs(x, y, 8);
    }
    return a.negative ? -c : c;
}

// its text as Python's str gives it
static void text(dec d, char *out) {
    char digs[32];
    uint32_t w[4] = {0};
    int n = limbs(d, w), count = 0;
    if (n == 0) {
        digs[count++] = '0';
    } else {
        uint32_t chunks[4];
        int k = 0;
        while (n > 0) {
            uint64_t rest = 0;
            for (int i = n - 1; i >= 0; i--) {
                uint64_t cur = (rest << 32) | w[i];
                w[i] = (uint32_t)(cur / 1000000000);
                rest = cur % 1000000000;
            }
            chunks[k++] = (uint32_t)rest;
            while (n > 0 && w[n - 1] == 0) n--;
        }
        count = sprintf(digs, "%u", chunks[k - 1]);
        for (int i = k - 2; i >= 0; i--) count += sprintf(digs + count, "%09u", chunks[i]);
    }
    int left = d.exponent + count;
    int dot = d.exponent <= 0 && left > -6 ? left : 1;
    char *o = out;
    if (d.negative) *o++ = '-';
    if (dot <= 0) {
        *o++ = '0';
        *o++ = '.';
        for (int i = 0; i < -dot; i++) *o++ = '0';
        memcpy(o, digs, count);
        o += count;
    } else if (dot >= count) {
        memcpy(o, digs, count);
        o += count;
        for (int i = 0; i < dot - count; i++) *o++ = '0';
    } else {
        memcpy(o, digs, dot);
        o += dot;
        *o++ = '.';
        memcpy(o, digs + dot, count - dot);
        o += count - dot;
    }
    if (left != dot) o += sprintf(o, "E%+d", left - dot);
    *o = 0;
}

static const dec ONE = {{1, 0, 0}, 0, 0};
static const dec CENT = {{1, 0, 0}, -2, 0};

// the monthly payment of a loan of `principal` at `r` a month over `months`, to the cent
static dec payment(dec principal, dec r, int months) {
    dec growth = ONE;
    dec step = add(ONE, r, r.negative);
    for (int k = 0; k < months; k++) growth = mul(growth, step);
    dec p = divide(mul(mul(principal, r), growth), add(growth, ONE, !ONE.negative));
    return quantize(p, CENT.exponent);
}

int main(void) {
    dec paid = {{0}}, interest = {{0}}, left = {{0}}, harmonic = {{0}}, e = {{0}}, root = {{0}};
    for (int round = 0; round < ROUNDS; round++) {
        paid = interest = left = zero(0, 0);
        for (int i = 0; i < LOANS; i++) {
            dec principal = from_int(5000 + 250 * (i % 97));
            dec r = divide(from_int(300 + 7 * (i % 61)), from_int(1200000));
            int months = 12 * (5 + i % 26);
            dec pay = payment(principal, r, months);
            dec owed = principal;
            for (int month = 0; month < months; month++) {
                dec due = quantize(mul(owed, r), CENT.exponent);
                interest = add(interest, due, due.negative);
                dec part = add(pay, due, !due.negative);
                owed = add(owed, part, !part.negative);
            }
            dec total = mul(pay, from_int(months));
            paid = add(paid, total, total.negative);
            left = add(left, owed, owed.negative);
        }
        harmonic = zero(0, 0);
        for (int k = 1; k <= HARMONIC; k++) {
            dec t = divide(ONE, from_int(k));
            harmonic = add(harmonic, t, t.negative);
        }
        e = zero(0, 0);
        dec term = ONE;
        dec tiny = {{1, 0, 0}, -30, 0};
        int k = 0;
        while (cmp(term, tiny) > 0) {
            e = add(e, term, term.negative);
            k++;
            term = divide(term, from_int(k));
        }
        root = ONE;
        dec two = from_int(2);
        for (int step = 0; step < 8; step++) {
            dec half = divide(two, root);
            dec sum = add(root, half, half.negative);
            root = divide(sum, two);
        }
    }
    char lines[4][256], a[64], b[64], c[64];
    text(paid, a);
    text(interest, b);
    text(left, c);
    sprintf(lines[0], "loans: %s paid, %s of it interest, %s left over", a, b, c);
    text(harmonic, a);
    sprintf(lines[1], "harmonic: %s", a);
    text(e, a);
    sprintf(lines[2], "e: %s", a);
    text(root, a);
    sprintf(lines[3], "square root of 2: %s", a);
    // (and all their digits added up)
    int checksum = 0;
    for (int i = 0; i < 4; i++) {
        printf("%s\n", lines[i]);
        for (char *p = lines[i]; *p; p++)
            if (*p >= '0' && *p <= '9') checksum += *p - '0';
    }
    printf("Checksum: %d\n", checksum);
    return 0;
}
