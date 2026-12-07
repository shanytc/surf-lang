#include <stdio.h>
#include <string.h>

/* The output of lambdas.sf, as it must be: each line was checked by hand. Its last line is
 * worked out here too: adders that each add their own number, and counters and greeters made
 * and let go of a thousand times. */
static const char *lines[] = {
    "3 7 12 -1 6",
    "30 15 56 5",
    "2.5 2.5 ABAB 9 11 2 16",
    "hello",
    "31.5",
    "add 13",
    "sub 7",
    "10 6",
    "13 30 20",
    "5 11",
    "16 49",
    "5",
    "12 -7 10 9",
    "40 2 6",
    "42 15 9",
    "1 2 3 4 5",
    "42 10 6",
    "6 101 10",
    "hello, Ann! bye, Bob!",
    "120 30",
    "1 2 3 1",
    "101 111",
    "111",
    "abb 3",
    "1107 11",
    "0 10 20",
    "10 12 14 14",
    "n=14",
    "0 m=0",
    "1001 1002",
    "6 4.5 <b> x-y 11",
    "10",
    "11 21 26 49",
    "<ab>",
    "23200 303",
    "13579",
    "97531",
};

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    int sum = 0, counted = 0;
    for (int i = 0; i < 1000; i++) sum += i;
    for (int round = 0; round < 1000; round++) {
        int count = 0;
        count += 1;
        count += 1;
        counted += count + round % 2;
        char text[32];
        counted += sprintf(text, "%d, x!", round);
    }
    printf("%d %d\n", sum, counted);
    return 0;
}
