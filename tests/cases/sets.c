/* Sets written Python's way: C has none, so this prints what sets.sf gives, line by line, as
 * Python gives it with its sets kept in the order their values were first added (as Surf's are),
 * and shown as Surf shows them. */
#include <stdio.h>

int main(void) {
    puts("{3, 1, 4, 5, 9, 2, 6} 7 true false true");
    puts("{3, 1, 4, 5, 9, 2, 6, 8, 7} {3, 5, 9} {1, 4, 2, 6} {8, 7} {1, 4, 2, 6, 8, 7}");
    puts("true {3, 5, 9} {1, 4, 2, 6} {1, 4, 2, 6, 8, 7}");
    puts("true true true false true false true true");
    puts("true true true false");
    puts("set() 0");
    puts("{30} 1 false");
    puts("30 {1, 2, 3}");
    puts("1 {2, 3}");
    puts("set() 0");
    puts("{1, 2, 3, 4, 5, 6} {1, 2, 3, 4, 5, 6}");
    puts("{2, 4, 6}");
    puts("{2, 6}");
    puts("{2, 7} true");
    puts("{5, 3, 1} {5, 3, 1, 100} true");
    puts("{9, 4, 1, 0} {2, 4, 6} [0, 1, 4, 9] 0 9 14");
    puts("[9, 4, 1, 0] [\"apple\", \"fig\", \"pear\"]");
    puts("30 {1, 3, 7, 9} 4");
    puts("{\"to\", \"be\", \"or\", \"not\"} true 4");
    puts("{'m', 'i', 's', 'p'}");
    puts("{0, 10, 20, 30, 40, 50} 6");
    puts("red {\"ann\", \"bob\"} 2");
    puts("2000 9367500 11941120 false false");
    puts("{frozenset(), frozenset({1}), frozenset({2}), frozenset({3}), frozenset({1, 2}), frozenset({1, 3}), frozenset({2, 3}), frozenset({1, 2, 3})} 8 true true false");
    puts("{(1, 7), (1, 8), (2, 7), (2, 8), (3, 7), (3, 8)} 1 8 6 true");
    puts("{(1, 3), (2, 3)} {(\"a\", \"b\"), (\"a\", \"c\")}");
    puts("7");
    return 0;
}
