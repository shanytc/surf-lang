#include <stdio.h>

int main(void) {
    int n = 0;
    for (;;) {
        n++;
        if (n % 2 == 0) continue;
        if (n > 7) break;
        printf("odd %d\n", n);
    }
    int d = 10;
    do {
        printf("do %d\n", d);
        d++;
    } while (d < 5);
    int c = 0;
    do {
        c++;
        if (c == 2) continue;
        printf("c %d\n", c);
    } while (c < 4);
    int w = 0;
    while (w < 10) {
        w++;
        if (w == 3) continue;
        if (w == 6) break;
        printf("w %d\n", w);
    }
    for (int i = 0; i < 4; i++) {
        for (int j = 0; j < 4; j++) {
            if (j > i) goto next_i;
            if (i == 3) goto done_tri;
            printf("tri %d %d\n", i, j);
        }
    next_i:;
    }
done_tri:
    for (int y = 0; y < 3; y++) {
        int x = 0;
        for (;;) {
            x++;
            if (x + y == 4) goto done_grid;
            if (x > 2) goto next_y;
            printf("cell %d %d\n", x, y);
        }
    next_y:;
    }
done_grid:;
    int found = 0;
    for (;;) {
        for (int a = 1; a < 10; a++)
            for (int b = 1; b < 10; b++)
                if (a * b == 42) {
                    found = a * 100 + b;
                    goto done_search;
                }
    }
done_search:
    printf("found %d\n", found);
    return 0;
}
