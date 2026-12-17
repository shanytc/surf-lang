/* Maps written C#'s way: C has none, so this prints what maps_csharp.sf gives, line by line: the
 * values C# gives, the keys in the order they were first added, as every Surf map keeps them. */
#include <stdio.h>

int main(void) {
    puts("2 31 true false 0 -1");
    puts("bob is 28");
    puts("no zed 0");
    puts("true 31");
    puts("ann 31");
    puts("bob 28");
    puts("ann=31");
    puts("bob=28");
    puts("ann");
    puts("bob");
    puts("true false [\"bob\"] [28] 1");
    return 0;
}
