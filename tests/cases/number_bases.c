#include <stdio.h>

#define MASK 0xFF
#if 0x10 > 15
#define BIG 1
#endif

const int FLAGS[4] = {0x1, 2, 4, 0x8};

int main(void) {
    int colour = 0x1E90FF;
    printf("%d %d %d\n", colour >> 16, (colour >> 8) & MASK, colour & 0xff);
    printf("%d %d %d %d %d\n", 11, 3, 017, 0777, 0XAbC);
    printf("%d %d %d %d\n", (int)0xFFFFFFFF, (int)0x80000000, 0x7FFFFFFF, -0x10);
    int all = 0;
    for (int i = 0; i < 4; i++) all |= FLAGS[i];
    printf("%d %d %d %d\n", all, BIG, 1 << 0x4, 0x10 * 2 + 010);
    return 0;
}
