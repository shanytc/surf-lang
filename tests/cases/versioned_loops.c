/* Versioned loops, parameters read as their arguments, small blocks copied (see versioned_loops.sf) */
#include <stdio.h>


int grid[100];
int g = 3;

int around(int x, int y) {
    int n = 0;
    for (int dy = -1; dy <= 1; dy++)
        for (int dx = -1; dx <= 1; dx++) {
            int nx = x + dx, ny = y + dy;
            if (nx < 0 || nx >= 10 || ny < 0 || ny >= 10) continue;
            n += grid[ny * 10 + nx];
        }
    return n;
}

int wide(int x, int y) {
    int n = 0;
    for (int dy = -2; dy < 3; dy++)
        for (int dx = -2; dx <= 2; dx++) {
            int nx = x + dx, ny = y + dy;
            if (nx <= -1 || nx > 9 || ny < 0 || ny >= 10) continue;
            n = n * 3 + grid[ny * 10 + nx];
        }
    return n;
}

void swap(int *a, int i, int j) {
    int t = a[i];
    a[i] = a[j];
    a[j] = t;
}

int bumped(int *a, int i, int j) {
    j = j + 1;
    return a[i] + a[j];
}

int next_g(void) {
    g = g + 2;
    return g;
}

int with_global(int *a, int i) {
    int s = a[i];
    s = s * 10 + next_g();
    return s + a[i];
}

int collatz(int n) {
    int steps = 0;
    while (n != 1) {
        if (n % 2 == 0) n = n / 2;
        else n = 3 * n + 1;
        steps++;
    }
    return steps;
}

int main(void) {
    for (int i = 0; i < 100; i++) grid[i] = (i * 7 + 3) % 5;
    int s = 0;
    for (int y = -1; y <= 10; y++)
        for (int x = -1; x <= 10; x++) s = s * 31 + around(x, y) + wide(x, y);
    printf("%d %d %d %d\n", s, around(0, 0), around(5, 5), wide(9, 9));
    int a[10] = {9, 3, 7, 1, 8, 2, 6, 4, 5, 0};
    for (int end = 9; end > 0; end--)
        for (int i = 0; i < end; i++)
            if (a[i] > a[i + 1]) swap(a, i, i + 1);
    for (int i = 0; i < 10; i++) printf("%d ", a[i]);
    printf("\n%d %d %d\n", bumped(a, 2, 3), bumped(a, 0, 8), with_global(a, g - 1));
    int longest = 0;
    for (int n = 1; n < 3000; n++) {
        int c = collatz(n);
        if (c > longest) longest = c;
    }
    printf("%d\n", longest);
    return 0;
}
