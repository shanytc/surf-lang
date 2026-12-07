#include <stdio.h>

int grid[25];

static int around(int x, int y) {
    int sum = 0;
    for (int dy = -1; dy <= 1; dy++)
        for (int dx = -1; dx <= 1; dx++) {
            int nx = x + dx, ny = y + dy;
            if (nx < 0 || nx >= 5 || ny < 0 || ny >= 5) continue;
            if (dx == 0 && dy == 0) continue;
            sum += grid[ny * 5 + nx];
        }
    return sum;
}

static int first_big(int from) {
    int found = -1;
    for (int i = 0; i < 4; i++) {
        if (grid[from + i] > 30) {
            found = from + i;
            break;
        }
    }
    return found;
}

int main(void) {
    for (int i = 0; i < 25; i++) grid[i] = (i * 17) % 41;
    int total = 0;
    for (int y = 0; y < 5; y++)
        for (int x = 0; x < 5; x++) total = total * 3 + around(x, y);
    printf("%d\n", total);
    printf("%d %d %d\n", first_big(0), first_big(10), first_big(21));
    int down = 0;
    int i;
    for (i = 6; i > 0; i -= 2) down = down * 10 + i;
    printf("%d %d\n", down, i);
    int k = 0, w = 0;
    while (k < 3) {
        w = w * 7 + grid[k * 4];
        k += 1;
    }
    printf("%d %d\n", w, k);
    int skipped = 0;
    for (int j = 0; j < 5; j++) {
        if (j % 2 == 1) continue;
        skipped += grid[j] * j;
    }
    printf("%d\n", skipped);
    int checked = 0;
    for (int j = 22; j < 27; j++) {
        if (j >= 25) break;
        checked += grid[j];
    }
    printf("%d\n", checked);
    return 0;
}
