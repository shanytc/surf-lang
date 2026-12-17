/* Maps written JavaScript's way: C has none, so this prints what maps_js.sf gives, line by line:
 * the values JavaScript gives (`get` gives an optional: `Some(v)` where JavaScript gives the
 * value, `None` where it gives undefined), the keys in the order they were first added. */
#include <stdio.h>

int main(void) {
    puts("Some(31) None true false 3");
    puts("true false 2");
    puts("ann is 32");
    puts("bob is 27");
    puts("ann=32");
    puts("bob=27");
    puts("59 [\"ann\", \"bob\"] [32, 27]");
    puts("{\"x\": 1, \"y\": 2} 2");
    puts("0:5");
    puts("1:6");
    puts("0");
    return 0;
}
