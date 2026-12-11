#include <stdio.h>
#define W 16

static int around(unsigned char *cells, int x, int y) {
    int count = 0;
    for (int dy = -1; dy < 2; dy++)
        for (int dx = -1; dx < 2; dx++) {
            int nx = x + dx, ny = y + dy;
            if (nx < 0 || nx >= W || ny < 0 || ny >= W) continue;
            count += cells[ny * W + nx];
        }
    return count;
}

static int inside(unsigned char *cells, int x, int y) {
    return cells[(y - 1) * W + (x - 1)] + cells[(y - 1) * W + x] + cells[(y - 1) * W + (x + 1)]
        + cells[y * W + (x - 1)] * 10 + cells[y * W + (x + 1)] * 10
        + cells[(y + 1) * W + (x - 1)] * 100 + cells[(y + 1) * W + x] * 100 + cells[(1 + y) * W + (x + 1)] * 100;
}

int main(void) {
    unsigned char cells[256];
    int state = 3;
    for (int i = 0; i < 256; i++) {
        state = (state * 75 + 74) % 65537;
        cells[i] = (unsigned char)(state % 3);
    }
    int total = 0, checked = 0;
    for (int y = 0; y < W; y++)
        for (int x = 0; x < W; x++) {
            total = total * 3 + around(cells, x, y);
            total = total % 1000003;
        }
    for (int y = 1; y < W - 1; y++)
        for (int x = 1; x < W - 1; x++) checked = (checked * 7 + inside(cells, x, y)) % 1000003;
    printf("%d %d\n", total, checked);
    return 0;
}
