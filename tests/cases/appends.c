// What appends.sf prints, worked out by hand: each piece added to what the string held when it was read.
#include <stdio.h>

int main(void) {
    puts("abcdefghijklmnopqrstuvwxyzabcdefghijklmn\303\251!one23 47 abcdefghijklmnopqrstuvwxyzabcdefghijklmn");
    puts("line 0;|line 1;|line 2;|line 3;|line 4;|line 0;|line 1;|line 2;|line 3;|line 4;|abline 0;|line 1;|line 2;|line 3;|line 4;|line 0;|line 1;|line 2;|line 3;|line 4;| 5");
    puts("line 0;|line 1;|line 2;|line 3;|line 4;|");
    puts("pp<>");
    puts("pp<>!");
    puts("pp<>!1pp<>!<>2");
    puts("first note, that's long enough for a block?! 1");
    puts("global gglobal gglobal gxyx 3");
    puts("zero and some more, added onezero and some more, added1 zero and some more");
    puts("through a pointer it grows.. through a pointer");
    puts("value vvalue vvalue vvalue v");
    puts("ab2");
    puts("abcdefghijklmnopqrstuvwxyzabcdefghijklmn\303\251!one23 captured!");
    return 0;
}
