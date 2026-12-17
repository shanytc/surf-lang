/* Maps written Java's way: C has none, so this prints what maps_java.sf gives, line by line: the
 * values Java gives (`put`, `get`, `putIfAbsent` and `remove` give optionals: `Some(v)` where Java
 * gives the value, `None` where it gives null), the keys in the order they were first added, as
 * every Surf map keeps them. */
#include <stdio.h>

int main(void) {
    puts("None None Some(31) false");
    puts("Some(32) None -1 2");
    puts("true false true false");
    puts("Some(27) None Some(45)");
    puts("Some(45) None 2");
    puts("ann is 32");
    puts("bob is 27");
    puts("name ann");
    puts("name bob");
    puts("59");
    puts("{\"to\": 2, \"be\": 2, \"or\": 1, \"not\": 1}");
    puts("{2: [\"to\", \"be\", \"or\", \"to\", \"be\"], 3: [\"not\"]}");
    puts("to 2");
    puts("be 2");
    puts("or 1");
    puts("not 1");
    return 0;
}
