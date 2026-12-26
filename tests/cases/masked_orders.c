#include <stdio.h>
static int test0(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 15) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 15) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 15) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 15) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 15) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 15) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 15) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 15) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 15) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 15) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 15) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 15) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 15) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 15) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 15) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 15) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 15) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 15) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 15) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 15) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 15) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 15) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 15) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 15) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 15) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 15) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 15) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 15) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 15) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 15) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 15) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 15) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 15) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 15) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 15) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 15) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 15) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 15) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 15) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 15) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test1(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 7) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 7) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 7) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 7) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 7) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 7) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 7) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 7) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 7) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 7) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 7) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 7) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 7) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 7) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 7) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 7) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 7) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 7) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 7) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 7) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 7) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 7) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 7) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 7) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 7) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 7) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 7) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 7) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 7) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 7) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 7) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 7) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 7) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 7) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 7) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 7) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 7) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 7) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 7) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 7) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test2(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 1) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 1) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 1) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 1) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 1) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 1) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 1) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 1) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 1) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 1) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 1) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 1) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 1) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 1) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 1) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 1) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 1) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 1) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 1) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 1) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 1) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 1) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 1) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 1) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 1) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 1) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 1) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 1) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 1) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 1) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 1) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 1) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 1) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 1) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 1) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 1) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 1) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 1) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 1) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 1) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test3(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 12) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 12) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 12) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 12) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 12) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 12) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 12) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 12) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 12) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 12) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 12) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 12) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 12) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 12) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 12) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 12) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 12) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 12) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 12) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 12) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 12) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 12) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 12) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 12) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 12) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 12) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 12) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 12) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 12) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 12) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 12) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 12) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 12) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 12) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 12) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 12) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 12) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 12) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 12) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 12) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test4(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 10) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 10) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 10) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 10) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 10) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 10) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 10) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 10) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 10) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 10) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 10) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 10) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 10) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 10) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 10) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 10) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 10) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 10) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 10) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 10) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 10) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 10) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 10) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 10) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 10) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 10) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 10) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 10) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 10) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 10) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 10) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 10) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 10) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 10) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 10) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 10) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 10) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 10) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 10) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 10) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test5(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 255) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 255) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 255) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 255) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 255) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 255) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 255) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 255) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 255) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 255) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 255) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 255) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 255) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 255) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 255) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 255) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 255) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 255) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 255) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 255) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 255) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 255) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 255) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 255) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 255) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 255) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 255) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 255) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 255) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 255) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 255) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 255) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 255) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 255) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 255) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 255) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 255) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 255) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 255) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 255) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test6(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 256) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 256) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 256) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 256) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 256) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 256) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 256) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 256) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 256) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 256) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 256) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 256) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 256) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 256) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 256) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 256) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 256) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 256) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 256) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 256) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 256) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 256) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 256) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 256) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 256) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 256) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 256) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 256) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 256) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 256) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 256) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 256) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 256) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 256) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 256) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 256) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 256) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 256) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 256) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 256) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test7(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 1023) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 1023) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 1023) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 1023) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 1023) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 1023) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 1023) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 1023) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 1023) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 1023) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 1023) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 1023) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 1023) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 1023) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 1023) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 1023) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 1023) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 1023) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 1023) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 1023) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 1023) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 1023) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 1023) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 1023) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 1023) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 1023) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 1023) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 1023) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 1023) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 1023) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 1023) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 1023) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 1023) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 1023) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 1023) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 1023) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 1023) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 1023) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 1023) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 1023) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int test8(int x) {
    unsigned n = 1;
    if (((int)(n ^ x) & 2147483647) > 0) { n = n * 3 + 1; } else { n = n ^ 1; }
    if (((int)(n ^ x) & 2147483647) >= 0) { n = n * 3 + 2; } else { n = n ^ 2; }
    if (((int)(n ^ x) & 2147483647) < 0) { n = n * 3 + 3; } else { n = n ^ 3; }
    if (((int)(n ^ x) & 2147483647) <= 0) { n = n * 3 + 4; } else { n = n ^ 4; }
    if (((int)(n ^ x) & 2147483647) > 1) { n = n * 3 + 5; } else { n = n ^ 5; }
    if (((int)(n ^ x) & 2147483647) >= 1) { n = n * 3 + 6; } else { n = n ^ 6; }
    if (((int)(n ^ x) & 2147483647) < 1) { n = n * 3 + 7; } else { n = n ^ 7; }
    if (((int)(n ^ x) & 2147483647) <= 1) { n = n * 3 + 1; } else { n = n ^ 8; }
    if (((int)(n ^ x) & 2147483647) > 2) { n = n * 3 + 2; } else { n = n ^ 9; }
    if (((int)(n ^ x) & 2147483647) >= 2) { n = n * 3 + 3; } else { n = n ^ 10; }
    if (((int)(n ^ x) & 2147483647) < 2) { n = n * 3 + 4; } else { n = n ^ 11; }
    if (((int)(n ^ x) & 2147483647) <= 2) { n = n * 3 + 5; } else { n = n ^ 12; }
    if (((int)(n ^ x) & 2147483647) > 3) { n = n * 3 + 6; } else { n = n ^ 13; }
    if (((int)(n ^ x) & 2147483647) >= 3) { n = n * 3 + 7; } else { n = n ^ 14; }
    if (((int)(n ^ x) & 2147483647) < 3) { n = n * 3 + 1; } else { n = n ^ 15; }
    if (((int)(n ^ x) & 2147483647) <= 3) { n = n * 3 + 2; } else { n = n ^ 16; }
    if (((int)(n ^ x) & 2147483647) > 4) { n = n * 3 + 3; } else { n = n ^ 17; }
    if (((int)(n ^ x) & 2147483647) >= 4) { n = n * 3 + 4; } else { n = n ^ 18; }
    if (((int)(n ^ x) & 2147483647) < 4) { n = n * 3 + 5; } else { n = n ^ 19; }
    if (((int)(n ^ x) & 2147483647) <= 4) { n = n * 3 + 6; } else { n = n ^ 20; }
    if (((int)(n ^ x) & 2147483647) > 7) { n = n * 3 + 7; } else { n = n ^ 21; }
    if (((int)(n ^ x) & 2147483647) >= 7) { n = n * 3 + 1; } else { n = n ^ 22; }
    if (((int)(n ^ x) & 2147483647) < 7) { n = n * 3 + 2; } else { n = n ^ 23; }
    if (((int)(n ^ x) & 2147483647) <= 7) { n = n * 3 + 3; } else { n = n ^ 24; }
    if (((int)(n ^ x) & 2147483647) > 8) { n = n * 3 + 4; } else { n = n ^ 25; }
    if (((int)(n ^ x) & 2147483647) >= 8) { n = n * 3 + 5; } else { n = n ^ 26; }
    if (((int)(n ^ x) & 2147483647) < 8) { n = n * 3 + 6; } else { n = n ^ 27; }
    if (((int)(n ^ x) & 2147483647) <= 8) { n = n * 3 + 7; } else { n = n ^ 28; }
    if (((int)(n ^ x) & 2147483647) > 12) { n = n * 3 + 1; } else { n = n ^ 29; }
    if (((int)(n ^ x) & 2147483647) >= 12) { n = n * 3 + 2; } else { n = n ^ 30; }
    if (((int)(n ^ x) & 2147483647) < 12) { n = n * 3 + 3; } else { n = n ^ 31; }
    if (((int)(n ^ x) & 2147483647) <= 12) { n = n * 3 + 4; } else { n = n ^ 32; }
    if (((int)(n ^ x) & 2147483647) > 255) { n = n * 3 + 5; } else { n = n ^ 33; }
    if (((int)(n ^ x) & 2147483647) >= 255) { n = n * 3 + 6; } else { n = n ^ 34; }
    if (((int)(n ^ x) & 2147483647) < 255) { n = n * 3 + 7; } else { n = n ^ 35; }
    if (((int)(n ^ x) & 2147483647) <= 255) { n = n * 3 + 1; } else { n = n ^ 36; }
    if (((int)(n ^ x) & 2147483647) > 256) { n = n * 3 + 2; } else { n = n ^ 37; }
    if (((int)(n ^ x) & 2147483647) >= 256) { n = n * 3 + 3; } else { n = n ^ 38; }
    if (((int)(n ^ x) & 2147483647) < 256) { n = n * 3 + 4; } else { n = n ^ 39; }
    if (((int)(n ^ x) & 2147483647) <= 256) { n = n * 3 + 5; } else { n = n ^ 40; }
    return (int)n;
}
static int kept(int x) {
    int low = x & 15;
    if (low > 7) { return low * 2; }
    return low + 1;
}
int main(void) {
    int xs[] = {0, 1, 2, 3, 4, 7, 8, 9, 12, 15, 16, 255, 256, 257, 1023, 65535, 2147483647, -1, -2, -8, -256, -2147483647};
    for (int i = 0; i < 22; i++) {
        int x = xs[i];
        printf("%d %d %d\n", x, 15, test0(x));
        printf("%d %d %d\n", x, 7, test1(x));
        printf("%d %d %d\n", x, 1, test2(x));
        printf("%d %d %d\n", x, 12, test3(x));
        printf("%d %d %d\n", x, 10, test4(x));
        printf("%d %d %d\n", x, 255, test5(x));
        printf("%d %d %d\n", x, 256, test6(x));
        printf("%d %d %d\n", x, 1023, test7(x));
        printf("%d %d %d\n", x, 2147483647, test8(x));
        printf("%d\n", kept(x));
    }
    return 0;
}
