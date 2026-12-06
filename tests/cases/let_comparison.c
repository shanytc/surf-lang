#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int main(void) {
    int t = 1 < 2;
    printf("%s\n", truth(t));
    return 0;
}
