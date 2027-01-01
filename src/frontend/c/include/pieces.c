// What a call of `sprintf` or `snprintf` whose format is known is made of (see `prints.rs`): each function puts one piece of the
// text at `at`, as much of it as there's room for before `end`, and gives where the next one goes. Nothing after a piece is
// written, and only those a program needs come into it.
#include <string.h>

int __sf_float_body(double x, int single, int conversion, int precision, int flags, unsigned char *out);
int __sf_low_zeros(unsigned long long x);

// A conversion's flags, as `prints.rs` gives them
enum { __surf_left = 1, __surf_plus = 2, __surf_space = 4, __surf_sharp = 8, __surf_zero = 16, __surf_below = 32 };

static char *__surf_add(char *at, char *end, const char *text, long long n) {
    if (end - at >= n) memcpy(at, text, n);
    else if (at < end) memcpy(at, text, end - at);
    return at + n;
}

static char *__surf_add_char(char *at, char *end, int c) {
    if (at < end) *at = (char)c;
    return at + 1;
}

static char *__surf_add_text(char *at, char *end, const char *text) {
    if (!text) text = "(null)";
    return __surf_add(at, end, text, strlen(text));
}

// The eight digits of `v`, below 100,000,000, each in a byte, the first in the lowest: `v` in two halves of four digits, both
// of those in two of two, all four of those in two of one.
static unsigned long long __surf_eight(unsigned long long v) {
    unsigned long long q = v * 109951163 >> 40, x = q + (v - q * 10000 << 32);
    unsigned long long h = x * 10486 >> 20 & 0x0000007F0000007Full, y = h + (x - h * 100 << 16);
    unsigned long long t = y * 103 >> 10 & 0x000F000F000F000Full;
    return t + (y - t * 10 << 8);
}

// The digits of `v` in base ten at `out`, where there's room for 24 bytes; how many.
static int __surf_digits(unsigned long long v, char *out) {
    int n = 0;
    unsigned long long parts[3];
    int count = 0;
    do parts[count++] = v % 100000000, v /= 100000000;
    while (v);
    unsigned long long digits = __surf_eight(parts[--count]) + 0x3030303030303030ull;
    // (the bits of the 0s it starts with, but for the last digit)
    int none = __sf_low_zeros(digits - 0x3030303030303030ull | 1ull << 56) & 56;
    digits >>= none;
    memcpy(out, &digits, 8);
    n = 8 - (none >> 3);
    while (count) {
        digits = __surf_eight(parts[--count]) + 0x3030303030303030ull;
        memcpy(out + n, &digits, 8);
        n += 8;
    }
    return n;
}

// `v` in base ten; `below`: it stands for a number below 0
static char *__surf_add_number(char *at, char *end, unsigned long long v, int below) {
    char text[24];
    if (below) {
        at = __surf_add_char(at, end, '-');
        v = 0 - v;
    }
    int n = __surf_digits(v, text);
    if (n < 4 || end - at < n) {
        for (int i = 0; i < n; i++) at = __surf_add_char(at, end, text[i]);
        return at;
    }
    // (its first bytes and its last, which may be the same)
    if (n < 8) {
        memcpy(at, text, 4);
        memcpy(at + n - 4, text + n - 4, 4);
    } else {
        memcpy(at, text, 8);
        if (n > 16) memcpy(at + 8, text + 8, 8);
        memcpy(at + n - 8, text + n - 8, 8);
    }
    return at + n;
}

static char *__surf_add_int(char *at, char *end, int x) {
    return __surf_add_number(at, end, x, x < 0);
}

static char *__surf_add_long(char *at, char *end, long long x) {
    return __surf_add_number(at, end, x, x < 0);
}

static char *__surf_add_unsigned(char *at, char *end, unsigned long long x) {
    return __surf_add_number(at, end, x, 0);
}

static char *__surf_add_many(char *at, char *end, char c, long long n) {
    for (; n > 0; n--) at = __surf_add_char(at, end, c);
    return at;
}

// `prefix`, `zeros` 0s and `n` characters at `body`, `width` wide
static char *__surf_add_field(char *at, char *end, const char *prefix, long long zeros, const char *body, long long n, int how, int width) {
    long long before = strlen(prefix), wide = width < 0 ? -(long long)width : width;
    long long pad = wide - n - zeros - before;
    if (width < 0) how |= __surf_left;
    if (!(how & (__surf_left | __surf_zero))) at = __surf_add_many(at, end, ' ', pad);
    at = __surf_add(at, end, prefix, before);
    if (!(how & __surf_left) && how & __surf_zero && pad > 0) zeros += pad;
    at = __surf_add_many(at, end, '0', zeros);
    at = __surf_add(at, end, body, n);
    if (how & __surf_left) at = __surf_add_many(at, end, ' ', pad);
    return at;
}

static char *__surf_add_letter(char *at, char *end, int c, int how, int width) {
    char body = (char)c;
    return __surf_add_field(at, end, "", 0, &body, 1, how & ~__surf_zero, width);
}

static char *__surf_add_part(char *at, char *end, const char *text, int how, int width, int precision) {
    if (!text) text = "(null)";
    long long n = 0;
    while ((precision < 0 || n < precision) && text[n]) n++;
    return __surf_add_field(at, end, "", 0, text, n, how & ~__surf_zero, width);
}

// `x` as conversion `letter` (`d`, `u`, `x`, `X`, `o`) with its flags
static char *__surf_add_whole(char *at, char *end, unsigned long long x, int letter, int how, int width, int precision) {
    char text[24], *stop = text + sizeof text, *d = stop, ten = (letter == 'X' ? 'A' : 'a') - 10;
    const char *prefix = "";
    unsigned base = letter == 'o' ? 8 : letter == 'd' || letter == 'u' ? 10 : 16;
    if (letter == 'd') {
        if ((long long)x < 0) prefix = "-", x = 0 - x;
        else if (how & __surf_plus) prefix = "+";
        else if (how & __surf_space) prefix = " ";
    }
    if (how & __surf_sharp && x && base == 16) prefix = letter == 'X' ? "0X" : "0x";
    if (base == 10) {
        for (; x; x /= 10) *--d = (char)('0' + x % 10);
    } else {
        for (int shift = base == 8 ? 3 : 4; x; x >>= shift) {
            char digit = (char)(x & base - 1);
            *--d = digit < 10 ? '0' + digit : ten + digit;
        }
    }
    if (precision < 0 && d == stop) *--d = '0';
    long long n = stop - d, zeros = 0;
    if (precision >= 0) {
        how &= ~__surf_zero;
        if (precision > n) zeros = precision - n;
    }
    if (how & __surf_sharp && base == 8 && !zeros && (!n || *d != '0')) zeros = 1;
    return __surf_add_field(at, end, prefix, zeros, d, n, how, width);
}

// `x` as conversion `letter` (`f`, `e`, `g` and the like)
static char *__surf_add_float(char *at, char *end, double x, int letter, int how, int width, int precision) {
    // (no double has more digits than 1074 after its point, or 309 before it)
    char text[1500], *body = text;
    const char *prefix = "";
    int n = __sf_float_body(x, 0, letter, precision > 1074 ? 1074 : precision, (how & __surf_plus ? 1 : 0) | (how & __surf_sharp ? 4 : 0), (unsigned char *)text);
    if (*body == '-' || *body == '+') {
        prefix = *body == '-' ? "-" : "+";
        body++;
        n--;
    } else if (how & __surf_space) {
        prefix = " ";
    }
    if (*body > '9') how &= ~__surf_zero;
    return __surf_add_field(at, end, prefix, 0, body, n, how, width);
}

// The 0 after the text from `to` to `at`, where there's room for it; how long the text is.
static int __surf_add_end(char *at, char *end, char *to, size_t room) {
    if (room) *(at < end ? at : end) = 0;
    return (int)(at - to);
}
