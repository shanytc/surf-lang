// See strings.sf. Each string is a block of its own, as C programs keep them.
#include "../common.h"
#define MANY 3000000

int main(void) {
    size_t count = 0, room = 0;
    char **v = NULL;
    for (int i = 0; i < MANY; i++) {
        char text[64];
        int n = snprintf(text, sizeof text, VARIANT ? "a longer name, number id%u" : "id%u", (unsigned)(next() % 10000000));
        if (count == room) v = realloc(v, (room = room ? room * 2 : 4) * sizeof *v);
        v[count] = malloc(n + 1);
        memcpy(v[count++], text, n + 1);
    }
    uint64_t bytes = 0;
    int sevens = 0;
    for (size_t i = 0; i < count; i++) {
        size_t n = strlen(v[i]);
        bytes += n;
        sevens += v[i][n - 1] == '7';
    }
    printf("%llu %d\n", (unsigned long long)bytes, sevens);
    for (size_t i = 0; i < count; i++) free(v[i]);
    free(v);
}
