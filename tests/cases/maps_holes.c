/* Keys taken out of maps (holes): C has no maps, so this prints what maps_holes.sf gives, line
 * by line, as Python gives it (its dictionaries keep the same order) and, for the loops that take
 * keys out as they go, as Go and C++ give it with the keys in that order. */
#include <stdio.h>

int main(void) {
    puts("{\"bob\": 27, \"cy\": 45, \"dee\": 22} 3 false -1");
    puts("{\"bob\": 27, \"cy\": 45, \"dee\": 22, \"ann\": 32} [\"bob\", \"cy\", \"dee\", \"ann\"] [27, 45, 22, 32]");
    puts("45 0 {\"bob\": 27, \"dee\": 22, \"ann\": 32} 3");
    puts("{} 0 []");
    puts("{\"eve\": 50} 1");
    puts("5 false -1 {1: 6} {1: 6}");
    puts("1000 32989000 7 20986");
    puts("2905 63478380 1191 1 0 9996");
    puts("100 2009800 0 99");
    puts("{\"q\": 2, \"s\": 4} {\"q\": 2, \"s\": 4, \"t\": 5} {\"z\": 0, \"q\": 2, \"s\": 4, \"t\": 5} 4");
    puts("18 8 {1: 1, 3: 9, 9: 81, 11: 121, 13: 169, 15: 225, 17: 289, 19: 361}");
    puts("2 {\"apple\": 3, \"pear\": 2}");
    puts("pear 2");
    puts("lime 7");
    return 0;
}
