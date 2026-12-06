#include <stdio.h>

#define ROWS 3
#define COLS 4
#define SCALE(n) ((n) * 10)

int main(void) {
    printf("== %s (%d) ==\n", "modules", COLS);
    printf("%d %d %d %d\n", ROWS * COLS, ROWS * COLS, ROWS * COLS, ROWS * COLS);
    int count = 0;
    count += SCALE(2);
    count += 5;
    printf("%d %d\n", count, 0);
    printf("%d %d %d %d\n", 1, 2, 1 * 10 + 2, 3 * 10 + 4);
    printf("%d %d\n", 2 * 2, COLS);
    printf("%d %d\n", 7 * 2, 2);
    return 0;
}
