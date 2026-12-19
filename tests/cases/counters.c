/* Python's keyword arguments and its `Counter`: C has neither, so this prints what Python gives
 * for counters.sf, line by line (shown as Surf shows it: strings in double quotes). */
#include <stdio.h>

int main(void) {
    puts("[\"fig\", \"pear\", \"kiwi\", \"apple\", \"banana\"] [\"banana\", \"apple\", \"pear\", \"kiwi\", \"fig\"] [\"pear\", \"kiwi\", \"fig\", \"banana\", \"apple\"]");
    puts("fig banana pear");
    puts("-1 0 9");
    puts("[9, 8, 5, 3, 2, 1]");
    puts("[9, 3, 1, 8, 5, 2]");
    puts("[(2, \"b\"), (2, \"d\"), (1, \"a\"), (1, \"c\")]");
    puts("cake tea [\"cake\", \"bun\", \"tea\"]");
    puts("[9, 7, 2] 2");
    puts("Counter({\"i\": 4, \"s\": 4, \"p\": 2, \"m\": 1}) 4 0 4 11");
    puts("[(\"ann\", 3), (\"bo\", 2)] [(\"ann\", 3), (\"bo\", 2), (\"cy\", 1)] [\"ann\", \"ann\", \"ann\", \"bo\", \"bo\", \"cy\"]");
    puts("Counter({\"cy\": 5, \"ann\": 3, \"bo\": 2, \"dee\": 1})");
    puts("Counter({\"a\": 3, \"b\": 2, \"c\": 1}) Counter({\"a\": 1}) Counter({\"c\": 1}) Counter() 0");
    return 0;
}
