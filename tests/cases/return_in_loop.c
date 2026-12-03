#include <stdio.h>

int find(int target) {
    int i = 0;
    while (i < 10) {
        if (i == target) {
            return i * 100;
        }
        i += 1;
    }
    return -1;
}

int first_pair(int sum) {
    int a = 0;
    while (a < 10) {
        int b = 0;
        while (b < 10) {
            if (a + b == sum && a * b == 12) {
                return a * 10 + b;
            }
            b += 1;
        }
        a += 1;
    }
    return -1;
}

void print_until(int limit) {
    int i = 0;
    while (1) {
        if (i == limit) {
            return;
        }
        printf("%d\n", i);
        i += 1;
    }
}

int count_down(int n) {
    while (n > 0) {
        return count_down(n - 1) + 1;
    }
    return 0;
}

int main(void) {
    printf("%d %d\n", find(3), find(42));
    printf("%d\n", first_pair(7));
    print_until(3);
    printf("%d\n", count_down(5));
    return 0;
}
