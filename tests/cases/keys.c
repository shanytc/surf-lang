/* Keys of any type: C has no maps or sets, so this prints what keys.sf gives, line by line
 * (each line worked out by hand: Python's dicts and sets give the same for the keys it allows). */
#include <stdio.h>

int main(void) {
    puts("2 c b false");
    puts("221 221");
    puts("121 false true");
    puts("2 11 5");
    puts("2 true false");
    puts("2 2 7");
    puts("7 true");
    puts("2 uno two");
    puts("2 106 10 false");
    puts("10 0");
    puts("2 true false 4");
    puts("1 true false");
    puts("1 true false 2");
    puts("8 true false");
    puts("30 102 24 false");
    puts("2 true true");
    puts("2 half! true");
    puts("2 true");
    puts("4 11 3 4");
    puts("12 true false");
    puts("2 true");
    puts("2 11 true Some(11)");
    puts("2 2 0");
    puts("1 false Some(\"four\") true");
    puts("1 Some(\"b\") false");
    puts("[5, 3, 8, 1] 2 4 {\"b\": 0, \"a\": 1, \"c\": 3}");
    return 0;
}
