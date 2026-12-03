#include <stdio.h>
#include <stdlib.h>

void fill(int *arr, int n) {
    int i = 0;
    while (i < n) {
        arr[i] = (i * 7) % 10;
        i += 1;
    }
}

void sort(int *arr, int n) {
    int i = 0;
    while (i < n) {
        int j = 0;
        while (j < n - 1 - i) {
            if (arr[j] > arr[j + 1]) {
                int t = arr[j];
                arr[j] = arr[j + 1];
                arr[j + 1] = t;
            }
            j += 1;
        }
        i += 1;
    }
}

int sum(int *arr, int n) {
    int total = 0, *p = arr, i = 0;
    while (i < n) {
        total += *p;
        p = p + 1;
        i += 1;
    }
    return total;
}

int main(void) {
    int n = 8;
    int *a = malloc(n * sizeof(int));
    fill(a, n);
    printf("%d %d\n", a[0], a[7]);
    sort(a, n);
    int i = 0;
    while (i < n) {
        printf("%d\n", a[i]);
        i += 1;
    }
    printf("%d\n", sum(a, n));
    printf("%d\n", *(a + 3));
    free(a);
    return 0;
}
