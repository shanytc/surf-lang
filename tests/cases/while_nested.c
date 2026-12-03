#include <stdio.h>

int main(void) {
    int i = 1;
    while (i <= 3) {
        int j = 1;
        while (j <= 3) {
            printf("%dx%d=%d\n", i, j, i * j);
            j += 1;
        }
        i += 1;
    }
    int k = 0;
    while (k < 0) {
        printf("never\n");
    }
    int sum = 0, n = 1;
    while (n <= 10000) {
        sum += n;
        n += 1;
    }
    printf("sum=%d\n", sum);
    return 0;
}
