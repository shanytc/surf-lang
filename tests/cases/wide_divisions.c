#include <stdio.h>

static void show(int x) {
    printf("%d: %d %d %d %d %d %d %d %d\n", x, x / 7, x % 7, x / 641, x % 641, x / 1000003, x % 1000003, x / 2147483647, x % 2147483647);
}

int main(void) {
    int edges[] = {-2147483647 - 1, -2147483647, -1000004, -1000003, -1000002, -642, -641, -8, -7, -6, -1, 0, 1, 6, 7, 8, 640, 641, 1000002, 1000003, 1000004, 2147483646, 2147483647};
    for (int i = 0; i < (int)(sizeof edges / sizeof edges[0]); i++) show(edges[i]);
    int state = 12345;
    int checksum = 0;
    int quotients = 0;
    for (int i = 0; i < 100000; i++) {
        state = state * 1103515245 + 12345;
        int x = state;
        checksum = (checksum * 31 + x) % 1000003;
        quotients += x / 1000003 + x / 7 - x % 13 + x / 100;
    }
    printf("%d %d\n", checksum, quotients);
    return 0;
}
