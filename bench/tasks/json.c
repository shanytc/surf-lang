// JSON read into a document and written back, with yyjson: `json MANY PASSES`, of MANY objects made here, the same as json.sf's.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

#include "yyjson.h"

static double now(void) {
    LARGE_INTEGER t, f;
    QueryPerformanceCounter(&t);
    QueryPerformanceFrequency(&f);
    return (double)t.QuadPart * 1000.0 / (double)f.QuadPart;
}

static uint64_t x = 88172645463325252u;
static uint64_t next(void) {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    return x;
}

static char *made;
static void say(const char *s) {
    while (*s) *made++ = *s++;
}
static void say_number(uint32_t n) { made += sprintf(made, "%u", n); }
static void say_float(void) {
    say_number((uint32_t)(next() % 100000));
    say(".");
    say_number((uint32_t)(next() % 10));
    say_number((uint32_t)(next() % 9) + 1);
}

static char *make(int many) {
    static const char *parts[] = {"Ka", "Lo", "Mir", "Sten", "Va", "Ohr", "Be", "Tun", "Are", "Qui", "Nor", "Ely"};
    char *text = malloc((size_t)many * 512 + 64);
    made = text;
    say("[");
    for (int i = 0; i < many; i++) {
        if (i) say(",");
        say("{\"id\":");
        say_number(i);
        say(",\"name\":\"");
        for (int k = (int)(next() % 3) + 2; k > 0; k--) say(parts[next() % 12]);
        say(" ");
        for (int k = (int)(next() % 4) + 2; k > 0; k--) say(parts[next() % 12]);
        say("\",\"email\":\"user");
        say_number(i);
        say("@example.com\",\"active\":");
        say(next() & 1 ? "true" : "false");
        say(",\"score\":");
        say_float();
        say(",\"tags\":[");
        for (int k = 0, n = (int)(next() % 5); k < n; k++) {
            if (k) say(",");
            say("\"");
            say(parts[next() % 12]);
            say("\"");
        }
        say("],\"address\":{\"street\":\"");
        say_number((uint32_t)(next() % 1000));
        say((next() & 7) == 0 ? " \\\"Old\\\" Road\\n" : " Main Street");
        say("\",\"city\":\"");
        say(parts[next() % 12]);
        if ((next() & 3) == 0) say("\xC3\xAB");
        say("\",\"zip\":");
        say_number((uint32_t)(next() % 100000));
        say("},\"balance\":-");
        say_float();
        say(",\"note\":null}");
    }
    say("]");
    *made = 0;
    return text;
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    char *text = make(atoi(argv[1]));
    size_t size = (size_t)(made - text);
    int passes = atoi(argv[2]), same = 0;
    double reading = 0, writing = 0;
    for (int i = 0; i <= passes; i++) {
        double from = now();
        yyjson_doc *d = yyjson_read(text, size, 0);
        if (!d) return 1;
        double read = now();
        size_t many;
        char *out = yyjson_write(d, 0, &many);
        double done = now();
        if (i) reading += read - from, writing += done - read;
        same = many == size && memcmp(out, text, size) == 0;
        free(out);
        yyjson_doc_free(d);
    }
    printf("bytes=%d same=%s\n%.3f ms (%.3f read, %.3f written)\n", (int)size, same ? "true" : "false", (reading + writing) / passes, reading / passes, writing / passes);
    return 0;
}
