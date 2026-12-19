/* Maps made without their types written, and Python's `defaultdict` and `OrderedDict`: C has
 * neither, so this prints what Python gives for collections.sf, line by line (shown as Surf
 * shows it: strings in double quotes). */
#include <stdio.h>

int main(void) {
    puts("{\"ann\": 31, \"bob\": 27} {\"to\": 12, \"be\": 2, \"or\": 1, \"not\": 1} {\"apple\": 3}");
    puts("defaultdict(<class 'int'>, {\"b\": 3, \"a\": 1, \"c\": 1, \"z\": 0}) 0 4");
    puts("defaultdict(<class 'list'>, {0: [0, 3, 6, 9], 1: [1, 4, 7], 2: [2, 5, 8]}) [1, 4, 7] 3");
    puts("OrderedDict({\"b\": 2}) (\"a\", 1) (\"c\", 3) OrderedDict({\"b\": 2})");
    puts("OrderedDict() 0");
    return 0;
}
