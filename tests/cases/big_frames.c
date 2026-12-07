#include <stdio.h>

static int far_end(int n) {
    volatile unsigned char buffer[60000];
    buffer[59999] = (unsigned char)n;
    buffer[0] = 1;
    return buffer[0] + buffer[59999];
}
static int deep(int n) {
    volatile int table[1500];
    table[1499] = n;
    table[0] = n * 2;
    if (n == 0) return 0;
    return table[1499] + table[0] + deep(n - 1);
}
static int huge(void) {
    volatile int big[100000];
    big[99999] = 7;
    big[50000] = 8;
    return big[99999] + big[50000];
}
static int over_a_page(int n) {
    volatile unsigned char over[4200];
    over[0] = (unsigned char)n;
    return over[0] * 2;
}
static int near_a_page(int n) {
    volatile unsigned char under[4000];
    under[0] = (unsigned char)n;
    return under[0] + over_a_page(n);
}

int main(void) {
    printf("%d %d %d %d\n", far_end(5), deep(30), huge(), near_a_page(3));
    int total = 0;
    for (int i = 0; i < 20; i++) total += far_end(i) + huge();
    printf("%d\n", total);
    return 0;
}
