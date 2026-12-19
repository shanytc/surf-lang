/* Maps' functions: C has none, so this prints what Python's, Rust's, Java's, C#'s and Go's
 * maps give for map_functions.sf, line by line (shown as Surf shows them: strings in double
 * quotes, optionals as `Some(v)` and `None`, keys in the order they were first added). */
#include <stdio.h>

int main(void) {
    puts("(\"cy\", 45) {\"ann\": 31, \"bob\": 27}");
    puts("{\"x\": 0, \"y\": 0, \"z\": 0} {0: 0, 2: 4, 4: 16} {\"pear\": 4, \"fig\": 3, \"banana\": 6}");
    puts("{\"a\": 1, \"b\": 2, \"c\": 3} true");
    puts("[\"al\", \"mo\", \"zed\"] [\"mo\", \"al\", \"zed\"] al zed [3, 5, 9]");
    printf("%s\n", "zed al mo ");
    puts("6 [(1, \"a\"), (2, \"b\"), (3, \"c\")]");
    puts("3 {2: 20, 4: 40, 6: 60}");
    puts("{2: 42, 4: 164, 6: 366}");
    puts("{2: 242, 4: 164, 6: 366, 3: 7}");
    puts("2 [2, 4, 6, 3, 10] 538");
    puts("5 0 (2, 0)");
    puts("Some(10) None Some(2) None");
    puts("{\"a\": 11, \"b\": 8}");
    puts("true 1 false 0 0");
    puts("1 {\"c\": 3}");
    return 0;
}
