#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

typedef struct { int16_t left, right; uint16_t gain; uint8_t tag; } Sample;

static int16_t clip(int n) { return (int16_t)n; }
static uint16_t wide(int n) { return (uint16_t)n; }
static int total(int16_t *samples, int count) {
    int sum = 0;
    for (int i = 0; i < count; i++) sum += samples[i];
    return sum;
}
static void bump(uint16_t *p) { *p += 1; }
static Sample louder(Sample s, uint16_t by) {
    s.gain += by;
    s.left *= 2;
    return s;
}
static uint16_t third(uint16_t values[4]) { return values[2]; }

static int16_t lowest = -32768;
static uint16_t table[4] = {1, 65535, 300};
static uint16_t scale = 40000;

static void show_i16(const int16_t *v, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%d", i ? ", " : "", v[i]);
    printf("]");
}
static void show_u16(const uint16_t *v, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%d", i ? ", " : "", v[i]);
    printf("]");
}
static void show_sample(Sample s) { printf("Sample { left: %d, right: %d, gain: %d, tag: %d }", s.left, s.right, s.gain, s.tag); }

int main(void) {
    int16_t a = 1000;
    uint16_t b = 50000;
    short c = -5;
    int16_t d = (int16_t)(a * 40);
    uint16_t e = 65535;
    printf("%d %d %d %d %d %d %d %d\n", a, b, c, d, e, a + b, b * 2, a * a);
    printf("%d %d %d %d %d\n", (int)sizeof(int16_t), (int)sizeof(uint16_t), (int)sizeof(short), (int)sizeof(Sample), (int)sizeof(int16_t[5]));

    printf("%d %d %d %d %d %d\n", clip(70000), wide(70000), clip(-40000), wide(-1), clip(32767), clip(32768));
    printf("%d %d %d %d %d %d\n", (int16_t)70000, (uint16_t)-1, (int16_t)32768, (uint16_t)(65536 + 7), (uint16_t)(-2), (int16_t)3.99);
    uint16_t big = 65535;
    int sum = big + 1;
    big += 1;
    int16_t top = 32767;
    top++;
    int16_t down = -32768;
    down -= 1;
    printf("%d %d %d %d\n", sum, big, top, down);

    int16_t samples[5] = {100, -200, 300, -400, 32767};
    show_i16(samples, 5);
    printf(" %d %d\n", total(samples, 5), 5);
    int16_t *p = &samples[1];
    *p = -1;
    p[1] = 12345;
    *(p + 2) += 1;
    p[3] = (int16_t)(p[3] + 1);
    show_i16(samples, 5);
    printf(" %d %d %d\n", (int)(p - &samples[0]), *(p + 1), p[0] + p[1]);
    uint16_t word = 65535;
    bump(&word);
    printf("%d\n", word);
    uint16_t parts = 0x1234;
    uint8_t *bytes = (uint8_t *)&parts;
    printf("%d %d\n", bytes[0], bytes[1]);
    bytes[1] = 0xFF;
    printf("%d\n", parts);

    Sample s = {-1, 2, 65535, 9};
    s.left -= 1;
    s.gain += 2;
    show_sample(s);
    printf(" %d\n", s.left + s.right);
    Sample t = louder(s, 40000);
    show_sample(t);
    printf(" %d %s\n", s.gain, truth(t.gain > s.gain));

    printf("%s %s %s %s %s %d %s\n", truth(a < b), truth(c < 0), truth(b > 40000), truth(e == 65535), truth(d < 0), lowest, truth(lowest < c));
    show_u16(table, 4);
    printf(" %d %d %d %d\n", third(table), table[1] + 1, scale, scale * 2);
    int16_t countdown = 3;
    int rounds = 0;
    while (countdown) {
        countdown--;
        rounds++;
    }
    for (uint16_t i = 65533; i != 2; i++) rounds += 10;
    printf("%d %d\n", rounds, countdown);

    double ratio = b / 4.0;
    char letter = (char)('a' + c + 7);
    printf("%.1f %c %.1f %d\n", ratio, letter, a * 1.5, -c);
    int16_t *heap = malloc(8 * sizeof(int16_t));
    for (int i = 0; i < 8; i++) heap[i] = (int16_t)(i * 5000);
    printf("%d %d %d\n", heap[6], heap[7], total(heap, 8));
    free(heap);
    printf("%d %d %d %d\n", a, b, c, e);
    return 0;
}
