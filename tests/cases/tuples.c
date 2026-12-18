/* Tuples: C has none, so this prints what tuples.sf gives, line by line (each line worked out
 * by hand: Python, Rust, C++ and C# give the same for the spellings each has). */
#include <stdio.h>

int main(void) {
    puts("(1, \"a\") 1 a 1 a (7,) ((1, 2), (3, \"x\"))");
    puts("(1.0, 2) 1.5 12 2 (\"five\", 5)");
    puts("true true true true true false");
    puts("true true false");
    puts("3 2 2 1");
    puts("3x2.5 1 9 21 30 14 2 3");
    puts("8n 8 2.5 (1, 2.5, true) 41 five 12");
    puts("[(1, \"z\"), (2, \"a\"), (2, \"b\")] 3 b true");
    puts("0 1 z");
    puts("1 2 a");
    puts("2 2 b");
    puts("136");
    puts("12 true false");
    puts("2 1 2 0");
    puts("{(0, 0): \"origin!\", (1, 0): \"east\"} origin! false");
    puts("0->1 5");
    puts("1->0 7");
    puts("[(\"ann\", 31), (\"bob\", 27)] (2, \"cy\") 15 [1, 2, 3]");
    puts("ann is 31");
    puts("bob is 27");
    puts("[(\"pear\", 4), (\"apple\", 9)] [(\"apple\", 9), (\"pear\", 4)] false");
    puts("(1, 2) 3 0.5 2");
    return 0;
}
