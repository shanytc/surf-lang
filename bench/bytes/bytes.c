// See bytes.sf.
#include "../common.h"
#define SIZE 1000000
#define ROUNDS 2000
static uint8_t data[SIZE];

static int count(uint8_t byte) {
    int n = 0;
    for (int i = 0; i < SIZE; i++)
        n += VARIANT ? data[i] < byte : data[i] == byte;
    return n;
}

int main(void) {
    for (int i = 0; i < SIZE; i++) data[i] = (uint8_t)(next() >> 24);
    uint64_t total = 0;
    for (int r = 0; r < ROUNDS; r++) total += (uint64_t)count((uint8_t)(r & 255));
    printf("%llu\n", (unsigned long long)total);
}
