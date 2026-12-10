/* Arrays written all through before read (see filled_lines.sf) */
#include <stdio.h>

int bars[10] = {3, 1, 4, 1, 5, 9, 2, 6, 5, 3};

static void draw(int i, int j) {
    unsigned char line[11] = {0};
    printf("top %d %d\n", i, j);
    for (int row = 6; row >= 1; row--) {
        for (int col = 0; col < 10; col++) {
            if (bars[col] < row) line[col] = ' ';
            else if (col == i || col == j) line[col] = '@';
            else line[col] = '#';
        }
        line[10] = 0;
        printf("|%s|\n", line);
    }
}

/* the last byte never written, but read: it stays 0 */
static int partial(void) {
    unsigned char line[11] = {0};
    int sum = 0;
    for (int r = 0; r < 3; r++) {
        for (int col = 0; col < 10; col++) line[col] = (unsigned char)(col + r);
        for (int k = 0; k < 11; k++) sum = sum * 7 + line[k];
    }
    return sum;
}

/* printed before the loop fills it */
static void early(void) {
    unsigned char line[6] = {0};
    for (int r = 0; r < 2; r++) {
        printf("[%d %d]", line[0], line[5]);
        for (int col = 0; col < 5; col++) line[col] = 'a' + col + r;
        line[5] = 0;
        printf("%s\n", line);
    }
}

int main(void) {
    draw(4, 7);
    draw(-1, 0);
    printf("%d\n", partial());
    early();
    return 0;
}
