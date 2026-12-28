#include <stdio.h>

static int digits(int n) { int d = 1; while (n >= 10) { n /= 10; d++; } return d; }

int main(void) {
    printf("%d %d %d %s\n", 3, 3, 1, "abc3");
    printf("%d %d %d\n", 4, 2, 10);
    int sum = 0;
    for (int i = 0; i < 2000; i++) {
        int all[32], n = 0, name = 1 + digits(i), k = 0;
        all[n++] = i;
        do {
            all[n++] = k + k + 1 + name + 2;
            k++;
            if (k == 5) break;
            if (k % 2 == 0) continue;
            all[n++] = -1;
        } while (k < 8);
        all[n++] = name;
        sum += n * 100 + all[n - 1] + all[2];
    }
    printf("%d\n", sum);
    printf("%d %s\n", 15, "abc3");
    return 0;
}
