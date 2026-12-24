// See intmap.sf. C has no map: a hash table written by hand, open addressing, half full at most.
#include "../common.h"
#define MANY 4000000
#define KEYS 1048576
typedef struct { uint64_t key, value; } Slot; // (a value of 0: an empty slot)
static Slot *slots;
static size_t mask, used;

static inline uint64_t key(uint64_t n) { return VARIANT ? n : n * 0x9E3779B97F4A7C15u; }
static inline size_t hash(uint64_t k) {
    k *= 0xD6E8FEB86659FD93u;
    return (size_t)(k ^ (k >> 32));
}
static inline Slot *find(uint64_t k) {
    size_t i = hash(k) & mask;
    while (slots[i].value && slots[i].key != k) i = (i + 1) & mask;
    return &slots[i];
}
static void grow(void) {
    Slot *old = slots;
    size_t size = old ? mask + 1 : 0;
    mask = size ? size * 2 - 1 : 15;
    slots = calloc(mask + 1, sizeof(Slot));
    for (size_t i = 0; i < size; i++)
        if (old[i].value) *find(old[i].key) = old[i];
    free(old);
}

int main(void) {
    grow();
    for (int i = 0; i < MANY; i++) {
        uint64_t k = key(next() % KEYS);
        Slot *s = find(k);
        if (!s->value) {
            if (++used * 2 > mask) {
                grow();
                s = find(k);
            }
            s->key = k;
        }
        s->value++;
    }
    uint64_t found = 0, sum = 0;
    for (int i = 0; i < MANY; i++) {
        uint64_t n = find(key(next() % (2 * KEYS)))->value;
        found += n > 0;
        sum += n;
    }
    printf("%llu %llu %llu\n", (unsigned long long)used, (unsigned long long)found, (unsigned long long)sum);
    free(slots);
}
