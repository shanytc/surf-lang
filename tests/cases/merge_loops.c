/* Merges (see merge_loops.sf) */
#include <stdio.h>

int out[64];

int merge_ptr(int *a, int na, int *b, int nb) {
    int *l = a, *r = b, *o = out;
    while (l < a + na && r < b + nb) {
        if (*r < *l) {
            *o = *r;
            r++;
        } else {
            *o = *l;
            l++;
        }
        o++;
    }
    while (l < a + na) {
        *o = *l;
        l++;
        o++;
    }
    while (r < b + nb) {
        *o = *r;
        r++;
        o++;
    }
    return o - out;
}

int merge_idx(int *a, int na, int *b, int nb) {
    int i = 0, j = 0, k = 0;
    while (i < na && j < nb) {
        if (a[i] <= b[j]) {
            out[k] = a[i];
            i++;
        } else {
            out[k] = b[j];
            j++;
        }
        k++;
    }
    while (i < na) {
        out[k] = a[i];
        i++;
        k++;
    }
    while (j < nb) {
        out[k] = b[j];
        j++;
        k++;
    }
    return k;
}

int show(int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 7 + out[i];
    printf("%d:", n);
    for (int i = 0; i < n && i < 8; i++) printf(" %d", out[i]);
    printf(" | %d\n", s);
    return s;
}

int main(void) {
    int a[10] = {1, 3, 3, 5, 7, 9, 9, 11, 20, 30};
    int b[10] = {0, 2, 3, 3, 8, 9, 10, 12, 13, 14};
    int c[3] = {100, 200, 300};
    int d[1] = {-5};
    show(merge_ptr(a, 10, b, 10));
    show(merge_idx(a, 10, b, 10));
    show(merge_ptr(a, 10, b, 0));
    show(merge_ptr(a, 0, b, 10));
    show(merge_ptr(c, 3, a, 10));
    show(merge_idx(a, 10, c, 3));
    show(merge_ptr(d, 1, d, 1));
    show(merge_idx(b, 4, a, 3));
    return 0;
}
