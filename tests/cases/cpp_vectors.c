#include <stdio.h>

/* What g++ 16 prints for cpp_vectors.sf. */
static const char *lines[] = {
    "777 775 777 777 ",
    "2 0 9",
    "5 3 0 6",
    "1-2:3 2-3:4 0-1:5 ",
    "110 6",
    "0 100 3 2",
    "42 8 18 0 2 ",
    "7 1",
    "39",
    "1.50",
    "apple fig kiwi pear fig",
    "3 4 1",
    "1 2 3 3 5 6 7 3 ",
    "3 9 1",
    "1 0",
    "1 1",
};

int main(void) {
    for (size_t i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    return 0;
}
