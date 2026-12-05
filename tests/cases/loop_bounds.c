#include <stdio.h>

int table[40];

static void fill(int *p, int n) {
    for (int i = 0; i < n; i++) p[i] = i * 3 + 1;
}

/* Sulfur's division: by -1 it negates, wrapping around */
static int quotient(int a, int b) { return b == -1 ? (int)(0u - (unsigned)a) : a / b; }
static int remainder_of(int a, int b) { return b == -1 ? 0 : a % b; }

int main(void) {
    fill(&table[0], 40);
    int total = 0;
    for (int i = 0; i < 40; i++) total += table[i];
    for (int i = 5; i < 40; i++) total += table[i] * 2;
    for (int i = 0; i <= 39; i++) total -= table[i] % 7;
    printf("%d\n", total);
    int down = 0;
    for (int i = 39; i >= 0; i--) down = (int)((unsigned)down * 3u + (unsigned)table[i]);
    for (int i = 39; i > 2; i -= 4) down += table[i] - table[i - 3];
    for (int i = 1; i < 38; i += 5) down ^= table[i + 2] + table[i - 1];
    printf("%d\n", down);
    int grid[24];
    for (int y = 0; y < 4; y++)
        for (int x = 0; x < 6; x++) grid[y * 6 + x] = y * 10 + x;
    int mixed = 0;
    int j = 23;
    for (int i = 0; i < 24; i++, j--) mixed += grid[i] * grid[j];
    for (int y = 0; y < 4; y++)
        for (int x = 1; x < 6; x++) mixed += grid[y * 6 + x] - grid[y * 6 + x - 1];
    printf("%d\n", mixed);
    unsigned char text[16];
    for (int i = 0; i < 15; i++) text[i] = 'a' + i;
    text[15] = 0;
    int seen = 0;
    int at = 0;
    for (at = 0; at < 15; at++) {
        if (text[at] == 'k') break;
        seen += text[at];
    }
    printf("%d %d %s\n", seen, at, text);
    int triangle = 0;
    for (int i = 0; i < 8; i++)
        for (int k = 0; k < 8; k++)
            if (k <= i) triangle += table[i * 4 + k];
    printf("%d\n", triangle);
    int smallest = -2147483647 - 1;
    int divided = 0;
    for (int d = 1; d < 9; d += 3) divided = divided * 5 + 1000 / d + 1000 % d;
    for (int d = -7; d <= -1; d += 3) divided = (int)((unsigned)divided * 5u + (unsigned)quotient(1000, d) + (unsigned)quotient(smallest, d) + (unsigned)remainder_of(smallest, d));
    for (int d = -1; d < 4; d += 2) divided = (int)((unsigned)divided * 5u + (unsigned)quotient(smallest, d) + (unsigned)remainder_of(77, d));
    int wrapped = 0;
    for (int i = 1; i <= 2147483647; i += 2147483647) {
        divided = (int)((unsigned)divided * 5u + (unsigned)quotient(smallest, i));
        wrapped += 1;
        if (wrapped == 3) break;
    }
    printf("%d\n", divided);
    int signs = 0;
    for (int i = 0; i < 4; i++)
        for (int k = 0; k < 3; k++) signs = (int)((unsigned)signs * 2u + (unsigned)(grid[(i - 1) * (k - 1) + 2] + grid[i - k + 2] - grid[(1 - i) * 2 + 4]));
    printf("%d\n", signs);
    return 0;
}
