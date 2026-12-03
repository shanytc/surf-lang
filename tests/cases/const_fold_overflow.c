#include <stdio.h>

int main(void) {
    int big = 50000;
    int q = big * big / 7; /* wraps to 32 bits first (compiled with -fwrapv) */
    printf("%d\n", q);
    return 0;
}
