/* A loop that gives a variable a number if any element is something (see any_match.sf) */
#include <stdio.h>


int found_in(int *a, int n, int e) {
    int taken = 0;
    for (int k = 0; k < n; k++)
        if (a[k] == e) taken = 1;
    return taken;
}

int marked(int *a, int n, int e, int start) {
    int mark = start;
    for (int k = 0; k < n; k++)
        if (a[k] == e) mark = -9;
    return mark;
}

int above(int *a, int n, int e) {
    int any = 7;
    for (int k = 0; k < n; k++)
        if (a[k] > e) any = 3;
    return any;
}

int main(void) {
    int a[40];
    for (int i = 0; i < 40; i++) a[i] = (i * 13 + 5) % 41;
    int sum = 0;
    for (int n = 0; n <= 40; n++) {
        for (int e = -1; e < 42; e += 3) {
            sum = sum * 3 + found_in(a, n, e) + marked(a, n, e, n) * 2 + above(a, n, e);
        }
    }
    printf("%d\n", sum);
    printf("%d %d %d %d\n", found_in(a, 40, a[0]), found_in(a, 40, a[39]), found_in(a, 40, a[17]), found_in(a, 40, 100));
    printf("%d %d %d\n", marked(a, 9, a[8], 4), marked(a, 9, 100, 4), above(a, 33, 39));
    return 0;
}
