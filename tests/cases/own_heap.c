#include <stdio.h>
#include <stdlib.h>
int step(int i, int size) {
    // (the first 40 bytes and the last, and one in each 512)
    if (i < 40 || i >= size - 40) { return i + 1; }
    if (i + 512 >= size - 40) { return size - 40; }
    return i + 512;
}

void fill(unsigned char* at, int size, int mark) {
    int i = 0;
    while (i < size) { at[i] = (mark + i) & 255; i = step(i, size); }
}

int wrong(unsigned char* at, int size, int mark) {
    int bad = 0;
    int i = 0;
    while (i < size) { if (at[i] != ((mark + i) & 255)) { bad += 1; } i = step(i, size); }
    return bad;
}

int main(void) {
    unsigned char** blocks = malloc(300 * sizeof(unsigned char*));
    int* sizes = malloc(300 * sizeof(int));
    int* marks = malloc(300 * sizeof(int));
    for (int i = 0; i < 300; i++) { blocks[i] = 0; sizes[i] = 0; marks[i] = 0; }
    unsigned seed = 12345;
    int bad = 0;
    int made = 0;
    int moved = 0;
    int freed = 0;
    for (int round = 0; round < 30000; round++) {
        seed = seed * 1103515245 + 12345;
        int which = (seed >> 8) % 300;
        seed = seed * 1103515245 + 12345;
        int kind = (seed >> 16) & 63;
        seed = seed * 1103515245 + 12345;
        int r = seed >> 7;
        // (most of them small, some of a few thousand bytes, a few of up to 300,000)
        int size = r % 200 + 1;
        if (kind >= 44) { size = r % 6000 + 1; }
        if (kind >= 58) { size = r % 40000 + 1; }
        if (kind >= 62) { size = r % 300000 + 1; }
        unsigned char* at = blocks[which];
        if (at == 0) {
            if ((kind & 1) == 0) {
                at = malloc(size);
            } else {
                at = calloc(size, 1);
                for (int i = 0; i < size; i++) { if (at[i] != 0) { bad += 1; } }
            }
            made += 1;
        } else {
            bad += wrong(at, sizes[which], marks[which]);
            if ((kind & 3) != 0) {
                free(at);
                blocks[which] = 0;
                freed += 1;
                continue;
            }
            at = realloc(at, size);
            // (as much of it as both have)
            for (int i = 0; i < 40 && i < size && i < sizes[which]; i++) { if (at[i] != ((marks[which] + i) & 255)) { bad += 1; } }
            moved += 1;
        }
        if (((unsigned long long)(size_t)at & (sizeof(unsigned char*) * 2 - 1)) != 0) { bad += 1; }
        blocks[which] = at;
        sizes[which] = size;
        marks[which] = round;
        fill(at, size, round);
    }
    for (int i = 0; i < 300; i++) { if (blocks[i] != 0) { bad += wrong(blocks[i], sizes[i], marks[i]); free(blocks[i]); } }
    printf("%d made, %d made bigger or smaller, %d given back, %d wrong\n", made, moved, freed, bad);
    // one block that grows byte by byte, then in big steps
    unsigned char* one = malloc(1);
    one[0] = 7;
    int size = 1;
    while (size < 3000) { size += 1; one = realloc(one, size); one[size - 1] = size & 255; }
    while (size < 3000000) { size = size * 3; one = realloc(one, size); one[size - 1] = 9; }
    int sum = 0;
    for (int i = 0; i < 3000; i++) { sum += one[i]; }
    printf("%d bytes, the first add up to %d\n", size, sum);
    free(one);
    free(0);
    return 0;
}
