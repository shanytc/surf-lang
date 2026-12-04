#include <stdio.h>
#include <stdlib.h>

int one(void) {
    return 7 / 7;
}

int main(void) {
    int *a = malloc(8);
    a[1] = 0;
    a[one()] = 42;
    printf("%d\n", a[1]);
    return 0;
}
