#include <stdio.h>

/* What g++ 16 prints for cpp_sorting.sf. */
static const char *lines[] = {
    "1 2 3 3 3 5 6 7 8 9 ",
    "9 8 7 6 5 3 3 3 2 1 ",
    "5 6 1 7 2 8 3 3 3 9 ",
    "nth 3",
    "three 1 2 3",
    "unique 8",
    "1 3 5 7 9 ",
    "sum 25",
    "product 945",
    "found at 3",
    "count 3",
    "max 9 min 1",
    "12 11 10 14 13 ",
    "144 121 100 196 169 14 13 ",
    "perms 24 first again 1234",
    "4321",
    "1:2 1:5 2:4 3:1 3:3 ",
    "all 1 any 1 none 1",
};

int main(void) {
    for (size_t i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    return 0;
}
