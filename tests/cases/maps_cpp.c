/* Maps written C++'s way: C has none, so this prints what maps_cpp.sf gives, line by line: the
 * values C++ gives (`m[k]` of a key that isn't there adds it with 0, `auto&` loop variables
 * change the map, the vector and the array), the keys in the order they were first added, as
 * every Surf map keeps them (a std::map would go through them sorted). */
#include <stdio.h>

int main(void) {
    puts("2 31 0 3");
    puts("1 0 true 27 false");
    puts("1 0 3");
    puts("ann 32");
    puts("bob 28");
    puts("dan 5");
    puts("eve 40");
    puts("gus 50");
    puts("fay 22");
    puts("366 366 66");
    puts("dan is 12");
    puts("no zz");
    puts("366");
    puts("dan 5");
    puts("3 two true 4");
    puts("x 10");
    puts("x 20");
    puts("x 30");
    puts("18");
    return 0;
}
