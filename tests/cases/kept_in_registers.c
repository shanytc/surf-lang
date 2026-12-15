#include <stdint.h>
#include <stdio.h>

static int counter = 0;
static uint32_t seed = 7;

static void bump(void) { counter += 10; }

static int deep(int n) {
    if (n <= 0) {
        counter += 100;
        return 0;
    }
    return 1 + deep(n - 1);
}

static void apply(void (*f)(void), int times) {
    if (times > 0) {
        f();
        apply(f, times - 1);
    }
}

static uint32_t next(void) {
    seed = seed * 1664525u + 1013904223u;
    return seed >> 8;
}

static int part(int a, int by) { return a / by + a % by; }

int main(void) {
    counter = 0;
    for (int i = 0; i < 60; i++) {
        counter += 1;
        bump();
    }
    printf("%d\n", counter);
    counter = 0;
    for (int i = 0; i < 60; i++) {
        counter += 1;
        apply(bump, i % 4);
    }
    printf("%d\n", counter);
    counter = 0;
    for (int i = 0; i < 60; i++) {
        counter += 1;
        deep(i % 4);
    }
    printf("%d\n", counter);
    counter = 0;
    for (int i = 0; i < 30; i++) {
        counter += 7;
        if (i % 10 == 0) printf("at %d\n", counter);
    }
    counter = 0;
    int length = 0;
    for (int i = 0; i < 50; i++) {
        counter += 2;
        length += 2;
    }
    printf("%d %d\n", counter, length);
    int total = 0;
    for (int n = -3; n < 40; n++) {
        if (n <= 16 && n % 3 != 1) {
            for (int i = 0; i < n; i++) total += i;
        }
    }
    printf("%d\n", total);
    int sum = 0;
    for (int i = 0; i < 1000; i++) {
        int a = (int)(next() % 24);
        int b = (int)(next() % 7);
        int x = (i * 37) & 255;
        if (x >= 0) sum += x;
        if (x > 255) sum -= 1000000;
        sum += part(a * b, 24) + part(i - 500, 5) + part(a - b, 3);
    }
    printf("%d\n", sum);
    return 0;
}
