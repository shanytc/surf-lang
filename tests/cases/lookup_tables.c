/* Returns of numbers chosen by an int (see lookup_tables.sf) */
#include <stdio.h>


int letter(int c) {
    if (c == 'a' || c == 'A' || c == 'h') return 1;
    if (c == 'd' || c == 'D' || c == 'l') return 2;
    if (c == 'w' || c == 'W' || c == 'k') return 3;
    if (c == 's' || c == 'S' || c == 'j') return 4;
    if (c == ' ') return 5;
    if (c == 'q' || c == 'Q' || c == 27) return 6;
    return 0;
}

// (the first test of 'x' counts; answers below 0)
int signs(int c) {
    if (c == 'x' || c == 0) return -7;
    if (c == 'y' || c == 'x') return 9;
    if (c == -3) return -128;
    if (c == 100) return 127;
    return -1;
}

// (255 apart: a table of 256)
int wide(int c) {
    if (c == 0) return 10;
    if (c == 100) return 20;
    if (c == 200) return 30;
    if (c == 255) return 40;
    return 50;
}

// (256 apart, three numbers, two variables: tested in turn)
int far(int c) {
    if (c == 0) return 1;
    if (c == 128) return 2;
    if (c == 256) return 3;
    if (c == 64) return 4;
    return 5;
}

int few(int c) {
    if (c == 1) return 7;
    if (c == 2) return 8;
    if (c == 3) return 9;
    return 0;
}

int mixed(int c, int d) {
    if (c == 1) return 1;
    if (d == 2) return 2;
    if (c == 3) return 3;
    if (c == 4) return 4;
    return 0;
}

int main(void) {
    int total = 0;
    for (int c = -5; c < 300; c++) {
        total = total * 31 + letter(c) * 5 + signs(c) + wide(c) * 3 + far(c) + few(c) + mixed(c, c - 1);
        if (letter(c) != 0 || signs(c) != -1 || wide(c) != 50 || far(c) != 5) {
            printf("%d: %d %d %d %d %d %d\n", c, letter(c), signs(c), wide(c), far(c), few(c), mixed(c, c - 1));
        }
    }
    printf("%d\n", total);
    return 0;
}
