/* Go's `maps` and `slices` packages, Java's `compute`, and a list compared with an array: C has
 * none of them, so this prints what map_packages.sf should, line by line (worked out by hand;
 * maps in the order their keys were put in, as Surf keeps them). */
#include <stdio.h>

int main(void) {
    puts("[\"fig\", \"kiwi\", \"pear\"] [3, 1, 2] true");
    puts("{\"pear\": 3, \"plum\": 4} {\"pear\": 3, \"fig\": 1, \"kiwi\": 2}");
    puts("true false 1 -1 8 1");
    puts("[1, 2, 5, 8] true");
    puts("[8, 5, 2, 1]");
    puts("{\"to\": 3, \"be\": 2, \"not\": 1}");
    puts("true true true");
    return 0;
}
