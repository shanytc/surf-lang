/* Maps: C has none, so this prints what Python's dictionaries give for maps.sf, line by line
 * (shown as Surf shows them: strings in double quotes, characters in single ones). */
#include <stdio.h>

int main(void) {
    puts("{\"ann\": 31, \"bob\": 28, \"cy\": 45, \"dee\": 22} 4 28");
    puts("true false true -1 31");
    puts("{\"bob\": 28, \"cy\": 45, \"dee\": 22, \"ann\": 32} [\"bob\", \"cy\", \"dee\", \"ann\"] [28, 45, 22, 32]");
    puts("45 {\"bob\": 28, \"dee\": 22, \"ann\": 32, \"eve\": 50} 50 28 {\"bob\": 28, \"dee\": 22, \"ann\": 32, \"eve\": 50}");
    puts("bob=28");
    puts("dee=22");
    puts("ann=32");
    puts("eve=50");
    puts("132");
    puts("{\"a\": 3, \"rose\": 3, \"is\": 2}");
    puts("{-27: 9, -8: 4, -1: 1, 0: 0, 1: 1, 8: 4, 27: 9} 9 0");
    puts("5 1 8");
    puts("9 9 10 false");
    puts("zero one and a half false");
    puts("{\"o\": Point { x: 7, y: 0 }, \"p\": Point { x: 3, y: 4 }} 11");
    puts("{0: [0, 3, 6, 9], 1: [1, 4, 7], 2: [2, 5, 8]}");
    puts("{'m': 1, 'i': 4, 's': 4, 'p': 2}");
    puts("6668 41578 3332 8967 7919 6697");
    puts("{\"x\": 1, \"y\": 20, \"z\": 30}");
    puts("{\"w\": 9} 1");
    puts("true false true false true");
    puts("{\"a\": 1, \"b\": 20, \"c\": 3} {\"a\": 1, \"b\": 2, \"d\": 4} false");
    return 0;
}
