// See building.sf: what it prints, as the compiler before these ways did.
#include <stdio.h>

int main(void) {
    fputs("0 0 \n", stdout);
    fputs("1 97 a\n", stdout);
    fputs("6 -1424385949 abcdef\n", stdout);
    fputs("7 -1206291356 abcdefg\n", stdout);
    fputs("8 1259673732 abcdefgh\n", stdout);
    fputs("9 395180133 abcdefghi\n", stdout);
    fputs("31 -312995114 abcdefghijklmnopqrstuvwxyzabcde\n", stdout);
    fputs("32 -1112913840 abcdefghijklmnopqrstuvwxyzabcdef\n", stdout);
    fputs("33 -140590569 abcdefghijklmnopqrstuvwxyzabcdefg\n", stdout);
    fputs("100 1347739762 abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuv\n", stdout);
    fputs("73 -953103562 start .-5000000, a longer piece that isn't short\303\274n\303\257.-3765433, .-2530866, \n", stdout);
    fputs("705 -164256159 start .-5000000, a longer piece that isn't short\303\274n\303\257.-3765433, .-2530866, \303\251-1296299, .-61732, \344\270\2551172835, a longer piece that isn't short.2407402, \303\274n\303\257.3641969, .4876536, .6111103, \303\2517345670, a longer piece that isn't short.8580237, .9814804, \303\274n\303\257.11049371, .12283938, .13518505, a longer piece that isn't short\344\270\25514753072, \303\25115987639, .17222206, \303\274n\303\257.18456773, .19691340, a longer piece that isn't short.20925907, .22160474, .23395041, \303\25124629608, \303\274n\303\257.25864175, a longer piece that isn't short.27098742, \344\270\25528333309, .29567876, .30802443, .32037010, a longer piece that isn't short\303\274n\303\257\303\25133271577, .34506144, .35740711, .36975278, .38209845, a longer piece that isn't short.39444412, \303\274n\303\257.40678979, \303\25141913546, .43148113, \n", stdout);
    fputs("36 1936111589 1 2 4 5 7 8 10 11 13 14 16 17 19 end\n", stdout);
    fputs("15 128879958 1 2 4 5 7 8 end\n", stdout);
    fputs("3 100571 end\n", stdout);
    fputs("45 209709675 0\0110\0110\0110\0110\011\n", stdout);
    fputs("0\0111\0112\0113\0114\011\n", stdout);
    fputs("0\0112\0114\0116\0118\011\n", stdout);
    fputs("0\0113\0116\0119\01112\011\n", stdout);
    fputs("\n", stdout);
    fputs("10 -634317659 abcdefghij\n", stdout);
    fputs("15 499018995 abcdefghijxxxxx\n", stdout);
    fputs("20 -1245043873 abcdefghijxxxxx01234\n", stdout);
    fputs("238 452468231 0;20000000000;40000000000;60000000000;80000000000;100000000000;120000000000;140000000000;160000000000;180000000000;200000000000;220000000000;240000000000;1:1, 3:9, 5:25, 7:49, 9:81, 11:121, 13:169, 15:225, 17:289, 19:361, 21:441, 23:529, \n", stdout);
    fputs("92 1433006220 one, two and more than seven, drei, , vier \303\237, x/one|two and more than seven|drei||vier \303\237|x|/\n", stdout);
    fputs("4 3478592 qqqq\n", stdout);
    fputs("51 -252435631 qqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\n", stdout);
    fputs("-808319528\n", stdout);
    fputs("588890 1200602582 48885 9 true\n", stdout);
    return 0;
}
