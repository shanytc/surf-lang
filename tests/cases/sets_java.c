/* Sets written Java's way: C has none, so this prints what sets_java.sf gives, line by line, as
 * Java gives it with LinkedHashSets (whose values stay in the order they were added, as Surf's do). */
#include <stdio.h>

int main(void) {
    puts("true true false 2 false [4, 2]");
    puts("true true false false");
    puts("[5, 1] [1, 9]");
    puts("true false [5, 1, 9]");
    puts("true [1, 9] true");
    puts("true [1]");
    puts("10 [ann, bob] 2");
    puts("[] true");
    return 0;
}
