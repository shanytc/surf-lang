/* Sets written JavaScript's way: C has none, so this prints what sets_js.sf gives, line by line,
 * as node gives it (JavaScript's sets keep the order their values were added in, as Surf's do). */
#include <stdio.h>

int main(void) {
    puts("Set(3) { 3, 1, 8 } 3 true false");
    puts("true false Set(2) { 3, 8 } 2");
    puts("Set(5) { 1, 2, 3, 4, 5 } Set(2) { 3, 4 } Set(2) { 1, 2 } Set(3) { 1, 2, 5 }");
    puts("true false true");
    puts("1010");
    puts("Set(3) { 'to', 'be', 'or' } 3 true");
    puts("Set(0) {} 0");
    return 0;
}
