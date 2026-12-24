// See text.sf: the text in a block that grows to twice its size, numbers written by hand.
#include "../common.h"

static char *text;
static size_t size, room;

static inline void more(size_t n) {
    if (size + n > room) {
        while (size + n > room) room = room ? room * 2 : 16;
        text = realloc(text, room);
    }
}
static inline void add(const char *s, size_t n) {
    more(n);
    memcpy(text + size, s, n);
    size += n;
}
static inline void add_char(char c) {
    more(1);
    text[size++] = c;
}
static inline void add_int(unsigned n) {
    char digits[12];
    int at = 12;
    do digits[--at] = '0' + n % 10; while (n /= 10);
    add(digits + at, 12 - at);
}

int main(void) {
#if VARIANT
    for (int i = 0; i < 60000000; i++) {
        uint64_t n = next();
        add_char(n % 32 == 0 ? '\n' : (char)(97 + n % 26));
    }
#else
    for (int i = 0; i < 4000000; i++) {
        uint64_t n = next();
        add("line ", 5);
        add_int(i);
        add(": ", 2);
        add_int(n % 1000000);
        add_char('\n');
    }
#endif
    int lines = 0;
    uint64_t check = 0;
    for (size_t i = 0; i < size; i++) {
        if (text[i] == '\n') lines++;
        check = check * 31 + (unsigned char)text[i];
    }
    printf("%llu %d %llu\n", (unsigned long long)size, lines, (unsigned long long)check);
    free(text);
}
