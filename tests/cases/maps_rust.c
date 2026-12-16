/* Maps written Rust's way: C has none, so this prints what maps_rust.sf gives, line by line:
 * the values Rust gives (checked with rustc: `insert`, `get` and `remove` give optionals), the
 * keys in the order they were first added, as every Surf map keeps them (a Rust BTreeMap would
 * print its keys sorted). */
#include <stdio.h>

int main(void) {
    puts("None None Some(31) false");
    puts("2 true false 32 27");
    puts("Some(32) None -1 28");
    puts("bob is 27");
    puts("no cy");
    puts("{\"ann\": 42, \"bob\": 28}");
    puts("Some(28) None {\"ann\": 42} 1");
    puts("1 squared is 1");
    puts("2 squared is 4");
    puts("3 squared is 9");
    puts("4 squared is 16");
    puts("1->1");
    puts("2->4");
    puts("3->9");
    puts("4->16");
    puts("{\"x\": 1, \"y\": 2, \"z\": 3} 2 6");
    puts("{\"to\": 2, \"be\": 2, \"or\": 1, \"not\": 1}");
    puts("key to");
    puts("key be");
    puts("key or");
    puts("key not");
    puts("sum 6");
    puts("{3: 3, 1: 1, 2: 1} true None");
    puts("{} true");
    puts("{\"seen\": 1} 1");
    return 0;
}
