#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef unsigned long long u64;

static u64 many(int count, int wide) {
    u64 sum = 0;
    for (int i = 0; i < count; i++) {
        char s[16];
        int n = sprintf(s, "%d", (int)((unsigned)i * (unsigned)wide));
        sum = sum * 31 + n;
        if (s[n - 1] == '7') sum += 1;
    }
    return sum;
}

static u64 sizes(int count) {
    u64 sum = 0;
    int n = 0;
    char last = 0;
    for (int i = 0; i < count; i++) {
        sum = sum * 131 + n;
        if (n > 0) sum += last;
        last = "abcdefghij"[i % 10];
        n++;
        if (n > 130) n = 0;
    }
    return sum + count;
}

static int accents(int count) {
    int sum = 0;
    for (int i = 0; i < count; i++) {
        char s[16];
        sum += sprintf(s, "%d", i) + 3;
        if (i % 3 == 0) sum += 1000;
    }
    return sum;
}

static int held(int count) {
    int same = 0, kept = 0, first = -1, end = -1;
    for (int i = 0; i < count; i++) {
        if (i >= 2) same++;
        if (i % 10 == 9) { kept++; if (first < 0) first = i; end = i; }
    }
    printf("text number %d text number %d %d text number %d text number %d\n", count - 2, count - 1, kept, first, end);
    return same;
}

static int changed(int count) {
    printf("some text 0 some text 7 some text 8 some text %d some text %d %d\n", count - 1, count - 9, count);
    return count;
}

static int few(int count) {
    int sum = count;
    for (int i = 0; i < count; i++) {
        char s[40];
        sum += sprintf(s, "%d of a few", i);
    }
    return sum;
}

static int cpp(int count) {
    int sum = count;
    for (int i = 0; i < count; i++) {
        char s[40];
        sum += sprintf(s, "name %d", i * 7);
    }
    return sum;
}

static int through(int count) {
    int sum = 0;
    for (int i = 0; i < count; i++) {
        char s[40];
        sum += sprintf(s, "name %d!", i) + 1;
    }
    return sum;
}

static int often(int count) {
    int sum = 0;
    for (int i = 0; i < count; i++) {
        char s[40];
        sum += sprintf(s, "%d of %d", i, count);
    }
    return sum;
}

int main(void) {
    printf("0 %d %llu\n", few(9), many(100000, 21474));
    printf("%llu %d %d\n", sizes(5000), cpp(5000), through(500));
    printf("%d\n", accents(5000));
    printf("%d\n", held(3000));
    printf("%d\n", changed(3000));
    int all = 0;
    for (int i = 0; i < 2000; i++) all += often(i % 40);
    printf("%d\n", all);
    int total = 0;
    for (int round = 0; round < 50; round++)
        for (int i = 0; i < round * 3; i++) {
            char s[40];
            total += sprintf(s, "r%d number %d", round, i);
        }
    printf("%d\n", total);
    return 0;
}
