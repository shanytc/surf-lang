#include <stdio.h>
#include <string.h>

int main(void) {
    unsigned long long sum = 0;
    for (int round = 0; round < 6; round++)
        for (int i = 0; i < 200000 + round * 30000; i++) sum = sum * 31 + (unsigned long long)(i * (round + 1));
    printf("%llu\n", sum);
    int chars = 0;
    for (int round = 0; round < 5; round++) {
        char text[40];
        for (int i = 0; i < 140000; i++) {
            int n = sprintf(text, "a longer word %d", i % 977 + round);
            chars += i == 70000 ? 1 : n;
            if (i % 2 == 0) chars += n + i % 3;
            if (i == 39999) chars += 40000 + n;
        }
    }
    printf("%d\n", chars);
    int total = 0;
    for (int round = 0; round < 4; round++)
        for (int i = 0; i < 150000; i++) total += i % 5;
    printf("%d\n", total);
    return 0;
}
