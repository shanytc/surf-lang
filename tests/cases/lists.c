#include <stdio.h>
#include <string.h>

/* The output of lists.sf, as it must be: each line was checked by hand. Its last line is
 * worked out here too: lists made, filtered, split and joined five hundred times. */
static const char *lines[] = {
    "[1, 2, 3] [4, 5, 6] [7] [8, 9] [10] [11, 12, 13] [14] [\"x\"] [1.5]",
    "105 3 3 30 12",
    "[1, 2, 3, 4, 5] [2.5] [7, 8, 9] 5 3",
    "[1, 2, 3, 100, 7, 7] 6 [] true",
    "0 100 82 82 0 10 [1, 100] [64, 82] [0, 1]",
    "[100, 5, 3, 9, 1, 7, 50, 3, 60] 9",
    "60 100 2 true false 2 true false true false",
    "[3, 7, 1, 9, 3, 5] [1, 3, 3, 5, 7, 9] 1 9 28 28",
    "[1, 1, 3, 3, 3, 3, 5, 5, 7, 7, 9, 9]",
    "[\"apple\", \"cherry\", \"fig\", \"pears\"] [Point { x: 1, y: 2 }, Point { x: 30, y: 4 }, Point { x: 5, y: 6 }] [[2, 4, 6], [2, 4, 6, 2]] 6 61025 3",
    "Team { name: \"red\", scores: [3, 4, 5], members: [\"Ann\"] } 12",
    "[6, 2, 8, 2, 10, 18, 4, 12, 10] [4, 5, 9, 6, 5] [\"3!\", \"1!\", \"4!\", \"1!\", \"5!\", \"9!\", \"2!\", \"6!\", \"5!\"] 36 5400 true false",
    "[13, 11, 11, 15, 19, 15] acfp",
    "[0, 1, 4, 9, 16, 25] [10, 18, 12, 10] [5, 6, 5] [\"APPLE\", \"CHERRY\", \"FIG\", \"PEARS\"]",
    "[\"the\", \"quick\", \"brown\", \"fox\"] 4 the-quick-brown-fox the, quick, brown, fox [3, 5, 5, 3]",
    "[\"a\", \"b\", \"c\"] [\"a\", \"b\", \"\", \"c\"] [\"a\", \"b\", \"c\"] true",
};

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    int count = 0, longest = 0;
    for (int round = 0; round < 500; round++) {
        /* the list is `round`, then 0, 1, ... below `round % 20`: its even values */
        if (round % 2 == 0) count++;
        for (int i = 0; i < round % 20; i++)
            if (i % 2 == 0) count++;
        char pieces[64];
        int length = sprintf(pieces, "%d%d", round, round * 2);
        if (length > longest) longest = length;
    }
    printf("%d %d\n", count, longest);
    int xs[] = {1, 2, 3}, ys[] = {1, 2, 3, 4};
    int n = 3, m = 3;
    int same = n == m && memcmp(xs, ys, n * sizeof(int)) == 0;
    printf("%s %s %s\n", same ? "true" : "false", same ? "false" : "true", same ? "true" : "false");
    m = 4;
    same = n == m && memcmp(xs, ys, n * sizeof(int)) == 0;
    printf("%s %s %s\n", same ? "true" : "false", same ? "false" : "true", same ? "true" : "false");
    return 0;
}
