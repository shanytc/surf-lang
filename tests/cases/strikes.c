#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef unsigned char u8;

static unsigned sum_of(const u8 *xs, int n) {
    unsigned sum = 1;
    for (int i = 0; i < n; i++) sum = sum * 31 + xs[i] + (unsigned)i;
    return sum;
}

static u8 *filled(int value, int n) {
    u8 *p = malloc(n);
    memset(p, value, n);
    return p;
}

static void primes(int n) {
    u8 *prime = filled(1, n + 1), *odd = filled(1, n);
    for (int i = 2; i * i <= n; i++)
        if (prime[i]) for (int j = i * i; j <= n; j += i) prime[j] = 0;
    for (int k = 3; k * k < n; k += 2)
        if (odd[k]) for (int j = k * k; j < n; j += 2 * k) odd[j] = 0;
    printf("%d %u %u\n", n, sum_of(prime, n + 1), sum_of(odd, n));
    free(prime);
    free(odd);
}

static void all_of(int n, int times) {
    u8 *hit = filled(0, n + 1);
    for (int i = 1; i < 1500; i++)
        for (int j = i * times + i; j <= n; j += i * times) hit[j] = 1;
    printf("%u\n", sum_of(hit, n + 1));
    free(hit);
}

static int counted(int n) {
    u8 *there = filled(1, n + 1);
    int count = 0;
    for (int i = 2; i <= n; i++)
        if (there[i]) {
            count++;
            for (int j = i * 2; j <= n; j += i) there[j] = 0;
        }
    free(there);
    return count;
}

static void uneven(int n, int last) {
    u8 *xs = filled(0, n + 1);
    int i = 3;
    while (i < 900) {
        for (int j = i; j <= n - i * 7; j += i) xs[j] = 1;
        if (i > last) break;
        i += 2;
    }
    printf("%d %u\n", i, sum_of(xs, n + 1));
    free(xs);
}

static void as_written(int n) {
    u8 *xs = filled(0, n + 1);
    int j = 0, sum = 0;
    for (int i = 200; i < 230; i++) {
        for (j = i; j <= n; j += i) xs[j] = 1;
        sum += j - n;
    }
    printf("%d %d %u\n", j, sum, sum_of(xs, n + 1));
    free(xs);
}

static void pointed(int n) {
    u8 *p = filled(1, n + 1);
    for (int i = 2; i * i <= n; i++)
        if (p[i]) for (int j = i * i; j <= n; j += i) p[j] = 0;
    unsigned sum = 1;
    for (int i = 0; i <= n; i++) sum = sum * 31 + p[i];
    printf("%u\n", sum);
    free(p);
}

static void in_turns(int n) {
    u8 *xs = filled(0, n + 1);
    for (int i = 100; i < 130; i++)
        for (int j = i; j <= n; j += i) xs[j] = i % 2 == 0;
    printf("%u\n", sum_of(xs, n + 1));
    free(xs);
}

static int long_ones(int n) {
    u8 *prime = filled(1, n + 1);
    int count = 0;
    for (int i = 2; i * i <= n; i++)
        if (prime[i]) for (int j = i * i; j <= n; j += i) prime[j] = 0;
    for (int i = 0; i <= n; i++) count += prime[i];
    free(prime);
    return count;
}

static unsigned below(void) {
    u8 *prime = malloc(2000000 + 1);
    memset(prime, 1, 2000000 + 1);
    for (int i = 2; i * i <= 2000000; i++)
        if (prime[i]) for (int j = i * i; j <= 2000000; j += i) prime[j] = 0;
    unsigned sum = sum_of(prime, 2000000 + 1);
    free(prime);
    return sum;
}

static unsigned beyond(void) {
    u8 *prime = malloc(3000000 + 1);
    memset(prime, 1, 3000000 + 1);
    for (int i = 2; i * i <= 3000000; i++)
        if (prime[i]) for (int j = i * i; j <= 3000000; j += i) prime[j] = 0;
    unsigned sum = sum_of(prime, 3000000 + 1);
    free(prime);
    return sum;
}

int main(void) {
    int sizes[] = {1, 4, 100, 32767, 32768, 32769, 262143, 262144, 262145, 294912, 294913, 400000};
    for (int i = 0; i < 12; i++) primes(sizes[i]);
    all_of(300000, 1);
    all_of(700000, 40);
    printf("%d %d\n", counted(300000), counted(5000));
    uneven(290000, 5000);
    uneven(290000, 400);
    as_written(270000);
    pointed(300000);
    pointed(1000);
    in_turns(280000);
    printf("%d\n", long_ones(280000));
    unsigned small = below(), large = beyond();
    printf("%u %u\n", small, large);
    return 0;
}
