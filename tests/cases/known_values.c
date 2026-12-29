#include <stdio.h>
#include <string.h>
#include <stdint.h>

typedef struct Cell { int value; struct Cell *next; } Cell;

static int total(Cell *p) {
    int sum = 0;
    while (p) {
        sum += p->value;
        p = p->next;
        if (!p) sum += 1000;
    }
    return sum;
}

static int odd_or_even(int x) {
    int said = 0;
    if (x & 1) { said += 1; x += 1; }
    said += 2;
    x = x / 2;
    if (x & 1) said += 4;
    return said;
}

typedef struct { char at[8000]; int size, chars; } Text;

static void put(Text *t, int c) {
    if (c < 128) t->at[t->size++] = (char)c;
    else { t->at[t->size++] = (char)(0xC0 | c >> 6); t->at[t->size++] = (char)(0x80 | (c & 63)); }
    t->chars++;
}

static uint32_t sum;
static void add(Text *t) { for (int i = 0; i < t->size; i++) sum = sum * 31 + (unsigned char)t->at[i]; }
static int chars(const char *s) { int n = 0; for (; *s; s++) n += (*s & 0xC0) != 0x80; return n; }

int main(void) {
    static Text letters, edge, over, mixed, masked;
    uint64_t x = 88172645463325252ULL;
    for (int i = 0; i < 3000; i++) {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        put(&letters, x % 32 == 0 ? '\n' : 97 + (int)(x % 26));
        put(&edge, 100 + (int)(x % 28));
        put(&over, 100 + (int)(x % 29));
        put(&mixed, x % 7 == 0 ? 0xE9 : 65 + (int)(x % 26));
        put(&masked, 32 + ((int)x & 63));
    }
    printf("%d %d %d %d %d\n", letters.chars, edge.chars, over.chars, mixed.chars, masked.chars);
    add(&letters); add(&edge); add(&over); add(&mixed); add(&masked);
    printf("%d\n", (int)sum);
    for (int i = -40; i < 40; i++) putchar(60 + i % 25);
    putchar('\n');
    uint64_t u = 18446744073709551609ULL;
    int zero = 0, some = 0;
    for (int k = 0; k < 12; k++) {
        if (u != 0) { if (u + 5 == 0) zero++; else some++; }
        u++;
    }
    printf("%d %d\n", zero, some);
    Cell c = {3, 0}, b = {2, &c}, a = {1, &b};
    printf("%d %d %d %d %d\n", a.value + 1, b.value + 10, -1, total(&a), total(0));
    uint32_t all = 0;
    for (int i = -9; i < 10; i++) all = all * 7 + odd_or_even(i);
    printf("%d\n", (int)all);
    const char *texts[] = {"", "a", "seven77", "eight888", "n\xC3\xA9", "a text of many more bytes than that"};
    for (int i = 0; i < 6; i++)
        for (int k = 0; k < 6; k++) {
            char j[200];
            sprintf(j, "%s%s%s", texts[i], texts[k], texts[i]);
            printf("%d true %s %s\n", chars(j), strcmp(j, texts[i]) == 0 ? "true" : "false", j);
        }
}
