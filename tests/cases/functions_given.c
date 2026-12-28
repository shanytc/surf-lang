#include <stdio.h>

/* What functions_given.sf must print: the same functions worked out by Python. */
static const char *lines[] = {
    "39 173 217",
    "86 9010 -106",
    "12011 18004 625625",
    "1024 35 256",
    "39 93 625",
    "81 16",
    "64 14",
    "4 5 -1",
    "ab!cde!! ababcdeabab",
    "45 4",
    "231 122",
    "27125",
};

int main(void) {
    for (size_t i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    return 0;
}
