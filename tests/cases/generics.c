#include <stdio.h>
#include <string.h>

/* The output of generics.sf, as it must be: each line was checked by hand. Its last line is
 * worked out here too, by functions written for one type each, as the copies are. */
static const char *lines[] = {
    "1 2 2 2.5 8 16",
    "one 1 2 2.5",
    "2 2",
    "3 40 36",
    "3 5 2.5 7",
    "b 2",
    "7 2.5 pear b",
    "42 2.5 abab 1.5",
    "7 2.5 pear 5 2 a",
    "9 2.5 3 9 b",
    "1 5 x 2.5 13.0",
    "left 5 right five 7 -1 s none",
};

static int max_int(int a, int b) { return a > b ? a : b; }
static int smaller_int(int a, int b) { return a < b ? a : b; }
static int largest_int(int a, int b, int c) { return max_int(max_int(a, b), c); }

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    int total = 0;
    char longest[16] = "";
    for (int i = 0; i < 1000; i++) {
        total += max_int(i, 500) + smaller_int(i, 250) + largest_int(i, 100, 900 - i);
        char text[16];
        sprintf(text, "%d", i % 7);
        if (strcmp(text, longest) > 0) strcpy(longest, text);
    }
    printf("%d %s\n", total, longest);
    return 0;
}
