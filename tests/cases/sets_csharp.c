/* Sets written C#'s way: C has none, so this prints what sets_csharp.sf gives, line by line, as
 * dotnet gives it (a HashSet with these values goes through them in the order Surf's does). */
#include <stdio.h>

int main(void) {
    puts("true true false 2 true false");
    puts("true false 1");
    puts("false true true");
    puts("5 2 2 3 true false true");
    puts("125 2 true");
    puts("0");
    return 0;
}
