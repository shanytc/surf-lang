// See wordcount.sf. A hash table written by hand; its keys are places in the text.
#include "../common.h"
#define MANY 8000000
#define WORDS (VARIANT ? 1000000 : 5000)
typedef struct { const char *word; uint32_t length, hash; int count; } Slot;
static Slot *slots;
static size_t mask, used;

static inline Slot *find(const char *word, uint32_t length, uint32_t hash) {
    size_t i = hash & mask;
    while (slots[i].word && (slots[i].hash != hash || slots[i].length != length || memcmp(slots[i].word, word, length)))
        i = (i + 1) & mask;
    return &slots[i];
}
static void grow(void) {
    Slot *old = slots;
    size_t size = old ? mask + 1 : 0;
    mask = size ? size * 2 - 1 : 15;
    slots = calloc(mask + 1, sizeof(Slot));
    for (size_t i = 0; i < size; i++)
        if (old[i].word) *find(old[i].word, old[i].length, old[i].hash) = old[i];
    free(old);
}
static int before(const Slot *a, const Slot *b) {
    uint32_t n = a->length < b->length ? a->length : b->length;
    int c = memcmp(a->word, b->word, n);
    return c ? c < 0 : a->length < b->length;
}

int main(void) {
    size_t size = 0, room = 1024;
    char *text = malloc(room);
    for (int i = 0; i < MANY; i++) {
        if (room - size < 32) text = realloc(text, room *= 2);
        size += sprintf(text + size, "w%u", (unsigned)(next() % WORDS));
        text[size++] = i % 12 == 11 ? '\n' : ' ';
    }
    grow();
    for (size_t i = 0; i < size;) {
        while (i < size && (text[i] == ' ' || text[i] == '\n')) i++;
        size_t start = i;
        uint32_t hash = 2166136261u;
        while (i < size && text[i] != ' ' && text[i] != '\n') hash = (hash ^ (uint8_t)text[i++]) * 16777619u;
        if (i == start) break;
        hash ^= hash >> 15;
        uint32_t length = (uint32_t)(i - start);
        Slot *s = find(text + start, length, hash);
        if (!s->word) {
            if (++used * 2 > mask) {
                grow();
                s = find(text + start, length, hash);
            }
            s->word = text + start;
            s->length = length;
            s->hash = hash;
        }
        s->count++;
    }
    const Slot *best = NULL;
    for (size_t i = 0; i <= mask; i++)
        if (slots[i].word && (!best || slots[i].count > best->count || (slots[i].count == best->count && before(&slots[i], best))))
            best = &slots[i];
    printf("%llu %llu %.*s %d\n", (unsigned long long)size, (unsigned long long)used, (int)best->length, best->word, best->count);
    free(slots);
    free(text);
}
