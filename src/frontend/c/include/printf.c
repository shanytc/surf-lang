// C's `printf` and its kin, for what Windows' own do in their own way: `%e` with three digits in its exponent, `1.#INF`,
// no `%zu`, no `snprintf` that ends its text. Read with a program that has a call of one that needs it (see `prints.rs`).
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int __sf_float_body(double x, int single, int conversion, int precision, int flags, unsigned char *out);

struct __surf_text {
    char *to;
    size_t room, n;
};

static void __surf_put(struct __surf_text *o, const char *text, size_t n) {
    if (o->n < o->room) {
        size_t left = o->room - o->n;
        memcpy(o->to + o->n, text, n < left ? n : left);
    }
    o->n += n;
}

static void __surf_fill(struct __surf_text *o, char c, long long n) {
    for (; n > 0; n--) __surf_put(o, &c, 1);
}

// `%a`: the number's digits in base 16, into `out` (after the sign and the `0x`)
static int __surf_hex(unsigned long long bits, int upper, long long precision, int sharp, char *out) {
    const char *digits = upper ? "0123456789ABCDEF" : "0123456789abcdef";
    unsigned long long part = bits & 0xFFFFFFFFFFFFFull;
    int e = (int)(bits >> 52 & 2047), n = 0;
    unsigned long long whole = e != 0;
    e = e ? e - 1023 : part ? -1022 : 0;
    if (precision >= 0 && precision < 13) {
        // (rounded to the nearest, to the even one of two)
        int drop = 52 - 4 * (int)precision;
        unsigned long long all = whole << 52 | part, half = 1ull << (drop - 1), rest = all & ((half << 1) - 1);
        all >>= drop;
        if (rest > half || rest == half && (all & 1)) all++;
        all <<= drop;
        whole = all >> 52;
        part = all & 0xFFFFFFFFFFFFFull;
    }
    out[n++] = digits[whole];
    if (precision < 0) precision = 13;
    if (precision > 0 || sharp) out[n++] = '.';
    for (long long i = 0; i < precision && i < 1000; i++) {
        out[n++] = digits[part >> 48 & 15];
        part = part << 4 & 0xFFFFFFFFFFFFFull;
    }
    out[n++] = upper ? 'P' : 'p';
    out[n++] = e < 0 ? '-' : '+';
    if (e < 0) e = -e;
    if (e >= 1000) out[n++] = digits[e / 1000];
    if (e >= 100) out[n++] = digits[e / 100 % 10];
    if (e >= 10) out[n++] = digits[e / 10 % 10];
    out[n++] = digits[e % 10];
    return n;
}

// The text of `f` with the values at `v`, as much of it as `room` bytes at `to` hold with the 0 after it; gives how long it is.
static int __surf_format(char *to, size_t room, const char *f, va_list v) {
    struct __surf_text o = {to, room ? room - 1 : 0, 0};
    char text[32];
    for (;;) {
        const char *s = f;
        while (*f && *f != '%') f++;
        if (f != s) __surf_put(&o, s, f - s);
        if (!*f) break;
        s = f++;

        int left = 0, plus = 0, space = 0, sharp = 0, zero = 0;
        for (;; f++) {
            if (*f == '-') left = 1;
            else if (*f == '+') plus = 1;
            else if (*f == ' ') space = 1;
            else if (*f == '#') sharp = 1;
            else if (*f == '0') zero = 1;
            else break;
        }
        long long width = 0, precision = -1;
        if (*f == '*') {
            width = va_arg(v, int);
            f++;
            if (width < 0) {
                left = 1;
                width = -width;
            }
        }
        while (*f >= '0' && *f <= '9') width = width * 10 + (*f++ - '0');
        if (*f == '.') {
            f++;
            precision = 0;
            if (*f == '*') {
                precision = va_arg(v, int);
                f++;
            }
            while (*f >= '0' && *f <= '9') precision = precision * 10 + (*f++ - '0');
        }
        int size = 4, wide = 0;
        if (*f == 'h') {
            size = 2;
            if (*++f == 'h') {
                size = 1;
                f++;
            }
        } else if (*f == 'l') {
            size = sizeof(long);
            wide = 1;
            if (*++f == 'l') {
                size = 8;
                f++;
            }
        } else if (*f == 'z' || *f == 'j' || *f == 't' || *f == 'L') {
            size = 8;
            f++;
        } else if (*f == 'I') {
            f++;
            size = 8;
            if (f[0] == '6' && f[1] == '4') f += 2;
            else if (f[0] == '3' && f[1] == '2') {
                size = 4;
                f += 2;
            }
        }
        int c = *f;
        if (!c) {
            __surf_put(&o, s, f - s);
            break;
        }
        f++;

        // a sign, a prefix, zeros, then `n` characters at `body`
        char sign = 0;
        const char *prefix = "", *body = text;
        char *made = 0;
        long long n = 0, zeros = 0;
        switch (c) {
        case '%':
            __surf_put(&o, "%", 1);
            continue;
        case 'c':
            text[0] = (char)va_arg(v, int);
            n = 1;
            zero = 0;
            break;
        case 's': {
            zero = 0;
            body = va_arg(v, const char *);
            if (!body) {
                body = "(null)";
                wide = 0;
            }
            if (wide) {
                const unsigned short *from = (const unsigned short *)body;
                while ((precision < 0 || n < precision) && from[n]) n++;
                body = made = malloc(n + 1);
                for (long long i = 0; i < n; i++) made[i] = from[i] < 256 ? (char)from[i] : '?';
                break;
            }
            while ((precision < 0 || n < precision) && body[n]) n++;
            break;
        }
        case 'd':
        case 'i':
        case 'u':
        case 'x':
        case 'X':
        case 'o':
        case 'p': {
            unsigned long long x;
            if (c == 'd' || c == 'i') {
                long long y = size == 8 ? va_arg(v, long long) : va_arg(v, int);
                if (size == 2) y = (short)y;
                if (size == 1) y = (signed char)y;
                x = y;
                if (y < 0) {
                    sign = '-';
                    x = 0 - x;
                } else {
                    sign = plus ? '+' : space ? ' ' : 0;
                }
            } else {
                x = size == 8 || c == 'p' ? va_arg(v, unsigned long long) : va_arg(v, unsigned);
                if (size == 2) x = (unsigned short)x;
                if (size == 1) x = (unsigned char)x;
            }
            if (c == 'p') {
                c = 'X';
                precision = 16;
                sharp = 0;
            }
            unsigned base = c == 'o' ? 8 : c == 'x' || c == 'X' ? 16 : 10;
            char *end = text + sizeof text, *d = end, ten = (c == 'X' ? 'A' : 'a') - 10;
            if (sharp && x && base == 16) prefix = c == 'X' ? "0X" : "0x";
            for (; x; x /= base) {
                char digit = (char)(x % base);
                *--d = digit < 10 ? '0' + digit : ten + digit;
            }
            if (precision < 0 && d == end) *--d = '0';
            n = end - d;
            body = d;
            if (precision >= 0) {
                zero = 0;
                if (precision > n) zeros = precision - n;
            }
            if (sharp && base == 8 && !zeros && (!n || *d != '0')) zeros = 1;
            break;
        }
        case 'n':
            if (size == 8) *va_arg(v, long long *) = o.n;
            else *va_arg(v, int *) = (int)o.n;
            continue;
        case 'a':
        case 'A': {
            double x = va_arg(v, double);
            unsigned long long bits;
            memcpy(&bits, &x, 8);
            body = made = malloc(1100);
            sign = bits >> 63 ? '-' : plus ? '+' : space ? ' ' : 0;
            if ((bits >> 52 & 2047) == 2047) {
                body = bits << 12 ? (c == 'A' ? "NAN" : "nan") : c == 'A' ? "INF" : "inf";
                n = 3;
                zero = 0;
            } else {
                prefix = c == 'A' ? "0X" : "0x";
                n = __surf_hex(bits, c == 'A', precision, sharp, made);
            }
            break;
        }
        case 'f':
        case 'F':
        case 'e':
        case 'E':
        case 'g':
        case 'G':
            body = made = malloc(1500);
            // (no double has more digits than these after its point)
            n = __sf_float_body(va_arg(v, double), 0, c, precision > 1074 ? 1074 : (int)precision, (plus ? 1 : 0) | (sharp ? 4 : 0), (unsigned char *)made);
            if (*body == '-' || *body == '+') {
                sign = *body++;
                n--;
            } else if (space) {
                sign = ' ';
            }
            if (*body > '9') zero = 0;
            break;
        default:
            __surf_put(&o, s, f - s);
            continue;
        }
        size_t before = strlen(prefix);
        long long pad = width - n - zeros - (long long)before - (sign != 0);
        if (!left && !zero) __surf_fill(&o, ' ', pad);
        if (sign) __surf_put(&o, &sign, 1);
        __surf_put(&o, prefix, before);
        if (!left && zero && pad > 0) zeros += pad;
        __surf_fill(&o, '0', zeros);
        __surf_put(&o, body, n);
        if (left) __surf_fill(&o, ' ', pad);
        free(made);
    }
    if (room) to[o.n < o.room ? o.n : o.room] = 0;
    return (int)o.n;
}

static int __surf_fprintf(FILE *f, const char *format, va_list v) {
    char near[400], *to = near;
    int n = __surf_format(near, sizeof near, format, v);
    if (n >= (int)sizeof near) {
        to = malloc((size_t)n + 1);
        if (!to) return -1;
        __surf_format(to, (size_t)n + 1, format, v);
    }
    size_t written = fwrite(to, 1, n, f);
    if (to != near) free(to);
    return written == (size_t)n ? n : -1;
}

static int __surf_printf(const char *format, va_list v) {
    return __surf_fprintf(stdout, format, v);
}

static int __surf_snprintf(char *to, size_t room, const char *format, va_list v) {
    return __surf_format(to, room, format, v);
}

static int __surf_sprintf(char *to, const char *format, va_list v) {
    return __surf_format(to, 0x7fffffff, format, v);
}
