#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int main(void) {
    int a = 5;
    a++;
    ++a;
    printf("a %d\n", a);
    a--;
    --a;
    --a;
    printf("a %d\n", a);
    int *arr = malloc(3 * 4);
    arr[0] = 10;
    arr[1] = 20;
    arr[2] = 30;
    arr[1]++;
    --arr[2];
    int *p = arr;
    (*p)++;
    p++;
    (*p)++;
    printf("arr %d %d %d\n", arr[0], arr[1], arr[2]);
    printf("p %d\n", *p);
    int t = 1, f = 0;
    printf("bools %s %s\n", truth(t), truth(f));
    free(arr);
    return 0;
}
