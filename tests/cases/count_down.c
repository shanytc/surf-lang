/* Count-down loop tests (see count_down.sf) */
#include <stdio.h>

int a[64];

int shift(int i, int value) {
    int j = i;
    int moves = 0;
    while (j > 0 && a[j - 1] > value) {
        a[j] = a[j - 1];
        moves++;
        j--;
    }
    a[j] = value;
    return j * 1000 + moves;
}

int down(int j) {
    int s = 0;
    while (0 < j) {
        s = s * 3 + j;
        j--;
    }
    return s * 10 + j;
}

int down_long(int j, int limit) {
    int s = 0;
    while (j > 0 && s < limit && a[j % 64] >= 0) {
        s += a[j % 64] + 1;
        j--;
    }
    return s * 100 + j;
}

int stepped(int n) {
    int s = 0;
    for (int j = n; j > 0; j--) {
        if (j % 3 == 0) continue;
        s += j;
        if (s > 400) break;
    }
    return s;
}

int skips(int j) {
    int s = 0;
    while (j > 0 && s < 1000) {
        j--;
        if (j % 4 == 1) continue;
        s += j;
    }
    return s * 10 + j;
}

// (not the form: lowered in an `if`, twice, by 2)
int maybe(int j) {
    int s = 0;
    while (j > 0 && s < 100) {
        s++;
        if (s % 2 == 0) j--;
    }
    return s * 100 + j;
}

int twice(int j) {
    int s = 0;
    while (j > 0) {
        s += j;
        j--;
        j--;
    }
    return s * 10 + j;
}

int by_two(int j) {
    int s = 0;
    while (j > 0) {
        s += j;
        j = j - 2;
    }
    return s * 10 + j;
}

int le_zero(int j) {
    int s = 0;
    while (j > 0) {
        s++;
        j--;
        if (j <= 0) s += 100;
    }
    return s;
}

int main(void) {
    for (int i = 0; i < 64; i++) a[i] = (i * 37 + 11) % 50;
    int s = 0;
    for (int i = 1; i < 64; i++) s = s * 7 + shift(i, a[i]);
    printf("%d\n", s);
    for (int i = 0; i < 64; i++) printf("%d ", a[i]);
    printf("\n");
    int least = -2147483647 - 1;
    printf("%d %d %d %d %d\n", shift(0, 5), down(5), down(0), down(-3), down(least));
    printf("%d %d %d %d\n", down_long(20, 300), down_long(0, 10), down_long(-7, 10), down_long(63, 50));
    printf("%d %d %d %d\n", stepped(30), stepped(0), stepped(-4), stepped(100));
    printf("%d %d %d %d\n", skips(20), skips(0), skips(-9), skips(least));
    printf("%d %d %d %d\n", maybe(10), maybe(0), maybe(-1), maybe(200));
    printf("%d %d %d %d\n", twice(9), twice(10), twice(0), twice(-5));
    printf("%d %d %d %d\n", by_two(9), by_two(10), by_two(1), by_two(least));
    printf("%d %d %d\n", le_zero(5), le_zero(0), le_zero(1));
    return 0;
}
