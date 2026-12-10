/* Arrays written in order (see prefix_arrays.sf) */
#include <stdio.h>


int sum_of(int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 7 + a[i];
    return s;
}

int top(int *values, int n, int want) {
    int order[12] = {0};
    int chosen = 0;
    while (chosen < want && chosen < n) {
        int best = -1;
        for (int e = 0; e < n; e++) {
            int taken = 0;
            for (int k = 0; k < chosen; k++)
                if (order[k] == e) taken = 1;
            if (!taken && (best < 0 || values[e] > values[best])) best = e;
        }
        order[chosen] = best;
        chosen++;
    }
    int s = 0;
    for (int k = 0; k < chosen; k++) s = s * 31 + order[k];
    return s;
}

// (read at the counter itself: the element there is still 0)
int at_counter(int n) {
    int a[8] = {0};
    int c = 0;
    int s = 0;
    while (c < n && c < 7) {
        s = s * 5 + a[c];
        a[c] = c + 3;
        c++;
    }
    return s * 100 + a[c];
}

// (the counter starts again: what's below it then may be old or 0)
int restart(int n) {
    int a[8] = {0};
    int c = 0;
    int s = 0;
    for (int r = 0; r < 2; r++) {
        while (c < n) {
            a[c] = c * r + 1;
            c++;
        }
        c = 1;
        for (int k = 0; k < c + 1; k++) s = s * 3 + a[k];
    }
    return s;
}

// (a counter that starts at 1: element 0 is never written)
int from_one(void) {
    int a[6] = {0};
    int c = 1;
    while (c < 5) {
        a[c] = c * c;
        c++;
    }
    int s = 0;
    for (int k = 0; k < c; k++) s = s * 10 + a[k];
    return s;
}

// (the array given to a function)
int passed(void) {
    int a[6] = {0};
    int c = 0;
    while (c < 3) {
        a[c] = 9 - c;
        c++;
    }
    return sum_of(a, 6);
}

// (a store the counter doesn't then pass)
int unpassed(void) {
    int a[6] = {0};
    int c = 0;
    while (c < 3) {
        a[c + 1] = 4;
        c++;
    }
    int s = 0;
    for (int k = 0; k < c; k++) s = s * 10 + a[k];
    return s;
}

int main(void) {
    int values[10] = {5, 9, 1, 9, 3, 7, 2, 8, 6, 4};
    printf("%d %d %d\n", top(values, 10, 4), top(values, 3, 12), top(values, 0, 5));
    printf("%d %d\n", at_counter(3), at_counter(9));
    printf("%d %d\n", restart(3), restart(0));
    printf("%d %d %d\n", from_one(), passed(), unpassed());
    return 0;
}
