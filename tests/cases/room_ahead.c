#include <stdio.h>

int main(void) {
    int counts[] = {0, 1, 7, 8, 9, 100, 5000};
    for (int k = 0; k < 7; k++) {
        int n = counts[k];
        int skipped = 0, end = n, moved = 0, sum = 0, held = 0, part = 0, grid = 0;
        for (int i = 0; i < n; i++) skipped += i % 3 != 0;
        for (int i = 0; i < end; i++) {
            moved++;
            if (i % 4 == 0 && end > 10) end--;
        }
        for (int i = 0; i < n; i++) {
            part += i;
            if (++held == 10) { sum += part; part = held = 0; }
        }
        for (int r = 0; r < n % 50; r++) for (int c = 0; c < 13; c++) grid += r * c + 1;
        printf("%d %d %d %d %d %d %d %d %d %d\n", n, n, n > 0 ? (n - 1) * (n - 1) : -1, n >= 3 ? (n - 2) * 2 : 0, n < 11 ? n : 11, skipped, n > 20 ? 21000 : n, sum + held, moved, grid);
    }
    puts("0 0 0");
    puts("word number 39 40 n17 39");
    puts("80 word number 39! word number 0!");
    puts("110");
    return 0;
}
