/* Maps written Go's way: C has none, so this prints what maps_go.sf gives, line by line: the
 * values Go gives (a key read that isn't there is a value of zeros, a nil map reads as an empty
 * one), the keys in the order they were first added, as every Surf map keeps them (Go's own
 * order changes from run to run). */
#include <stdio.h>

int main(void) {
    puts("2 31 0 2");
    puts("27 true 0 false 2");
    puts("ann is 31");
    puts("no cy");
    puts("ann -> 32");
    puts("dan -> 5");
    puts("2 37");
    puts("3 20 4 0");
    puts("to 2");
    puts("be 2");
    puts("or 1");
    puts("not 1");
    puts("ant true 0 2");
    puts("0 0 0 false");
    puts("1 1");
    puts("3 9");
    return 0;
}
