// What read_before.sf prints, worked out by hand: each value read is the one from before the call.
#include <stdio.h>

int main(void) {
    puts("global text number 1x");
    puts("global text number 1x");
    puts("global text number 1/x");
    puts("global text number 1x");
    puts("falsetrue");
    puts("global text number 1 x");
    puts("global text number 1");
    puts("field text number 5x");
    puts("field was changed 19/x");
    puts("field was changed 20x");
    puts("list item number 1y");
    puts("replaced item 2/y");
    puts("4");
    puts("GLOBAL TEXT NUMBER 1x");
    puts("truesxmething else entirely 20");
    puts("2");
    puts("2 9");
    puts("[8, 8, 8, 8]");
    puts("[9, 9, 9, 9]");
    puts("first item is long 1x");
    puts("first item is long 1 x");
    puts("map value one 1x");
    puts("struct text one 1xtrue");
    puts("struct text one 19sxrucx xexx replaced");
    puts("first item is long 1xsecond 2");
    puts("2[5, 5, 5]");
    puts("1");
    puts("2");
    puts("3");
    puts("4");
    puts("first item is long 1");
    puts("second 2");
    puts("true");
    return 0;
}
