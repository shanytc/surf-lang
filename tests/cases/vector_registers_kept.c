#include <stdint.h>
#include <stdio.h>

static uint32_t words[640];

static uint32_t mix(uint32_t a, uint32_t b, uint32_t far_one) {
    uint32_t y = (a & 0x80000000u) | (b & 0x7fffffffu);
    return far_one ^ (y >> 1) ^ ((0u - (y & 1u)) & 0x9908b0dfu);
}

static void stir(uint32_t *s, int times) {
    for (int k = 0; k < 227; k++) s[k] = mix(s[k], s[k + 1], s[k + 397]);
    for (int i = 0; i < 600; i++) {
        uint32_t y = s[i];
        y = y ^ (y >> 11);
        y = y ^ ((y << 7) & 0x9d2c5680u);
        y = y ^ ((y << 15) & 0xefc60000u);
        s[i] = y ^ (y >> 18);
    }
    if (times > 1) stir(s + 3, times - 1);
}

static uint32_t sum(uint32_t *s, int n, int times) {
    uint32_t a = 0, b = 0, c = 0;
    for (int i = 0; i < n; i++) {
        a += s[i];
        b ^= s[i] * 3u;
        c += (s[i] >> 3) + (uint32_t)i;
    }
    return times > 1 ? a + sum(s + 1, n, times - 1) : a ^ b ^ c;
}

static void floats(double *x, double *y, int n, int times) {
    for (int i = 0; i < n; i++) x[i] = x[i] * 0.5 + y[i] * 0.25 - (x[i] - y[i]) * 0.125 + (y[i] + 3.0) * 0.0625 + 1.0;
    if (times > 1) floats(y, x, n, times - 1);
}

int main(void) {
    for (int i = 0; i < 640; i++) words[i] = (uint32_t)i * 2654435769u;
    double xs[40], ys[40];
    for (int i = 0; i < 40; i++) { xs[i] = i * 0.5; ys[i] = 10.0 - i * 0.25; }
    double a = 1.5, b = 2.5, c = 3.5, d = 4.5, e = 5.5, f = 6.5, g = 7.5, h = 8.5, total = 0.0;
    for (int i = 0; i < 50; i++) {
        stir(&words[0], 1 + i % 4);
        a += 0.25;
        b -= 0.5;
        uint32_t seen = sum(&words[0], 600, 1 + i % 2);
        c += a * 0.5;
        d -= b * 0.25;
        floats(&xs[0], &ys[0], 40, 1 + i % 3);
        e += 1.5;
        f = f * 0.5 + 1.0;
        g += e - f;
        h -= g * 0.125;
        total += a + b + c + d + e + f + g + h + (double)(seen % 1000u);
    }
    printf("%.6f %.6f %.6f %.6f\n%.6f %.6f %.6f %.6f\n", a, b, c, d, e, f, g, h);
    printf("%.6f %.6f %.6f\n", total, xs[7], ys[39]);
    printf("%u %u %u\n", words[0], words[226], words[599]);
    return 0;
}
