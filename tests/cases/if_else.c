#include <stdio.h>

void classify(int n) {
    if (n < 0) {
        printf("negative\n");
    } else if (n == 0) {
        printf("zero\n");
    } else if (n < 10) {
        printf("small\n");
    } else {
        printf("large\n");
    }
}

int main(void) {
    classify(-5);
    classify(0);
    classify(7);
    classify(42);
    if (1) {
        printf("no else\n");
    }
    if (0) {
        printf("never\n");
    }
    if (3 > 2 && 2 > 1) {
        printf("both\n");
    }
    printf("done\n");
    return 0;
}
