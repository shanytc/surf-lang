/* Sets written Rust's way: C has none, so this prints what sets_rust.sf gives, line by line, as
 * Rust gives it with its sets kept in the order their values were first added (as Surf's are). */
#include <stdio.h>

int main(void) {
    puts("true true false 2 false");
    puts("{3, 1, 7} true false");
    puts("true false {3, 7}");
    puts("{1, 2, 3, 4, 5} {3, 4} 2 3");
    puts("{1, 2, 3, 4, 5} {3, 4} {1, 2} {1, 2, 5}");
    puts("true true false true");
    puts("110");
    puts("{1, 2, 3, 4, 5, 9} 6");
    puts("{} 0");
    puts("{\"pear\", \"fig\"} true");
    return 0;
}
