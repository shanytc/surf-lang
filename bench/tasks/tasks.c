// The common tasks, in C: `tasks ints MANY PASSES`, `tasks sort MANY PASSES`, `tasks csv MANY PASSES`, of text and numbers made
// here. Each does its work once
// untimed, then PASSES times: prints a checksum of what came out, and the milliseconds a pass took.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
static double now(void) {
    LARGE_INTEGER t, f;
    QueryPerformanceCounter(&t);
    QueryPerformanceFrequency(&f);
    return (double)t.QuadPart * 1000.0 / (double)f.QuadPart;
}
#else
#include <time.h>
static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec * 1000.0 + (double)t.tv_nsec / 1e6;
}
#endif

static uint64_t x = 88172645463325252u;
static uint64_t next(void) {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    return x;
}

static uint8_t *put_number(uint8_t *p, uint32_t n) {
    uint8_t digits[10];
    int many = 0;
    do {
        digits[many++] = (uint8_t)(48 + n % 10);
        n /= 10;
    } while (n);
    while (many) *p++ = digits[--many];
    return p;
}

// whole numbers below a billion, one a line
static uint8_t *made_ints(int many, int64_t *size) {
    uint8_t *text = malloc((size_t)many * 10 + 64), *p = text;
    for (int i = 0; i < many; i++) {
        p = put_number(p, (uint32_t)(next() % 1000000000));
        *p++ = '\n';
    }
    *size = p - text;
    return text;
}

// lines `Station;-12.3` of 154 stations
static uint8_t *made_csv(int many, int64_t *size) {
    static const char *parts[] = {"Ka", "Lo", "Mir", "Sten", "Va", "Ohr", "Be", "Tun", "Are", "Qui", "Nor", "Ely"};
    static uint8_t names[154][32];
    static int lengths[154];
    for (int i = 0; i < 154; i++) {
        uint8_t *p = names[i];
        for (int k = (int)(next() % 4); k >= 0; k--)
            for (const char *c = parts[next() % 12]; *c; c++) *p++ = (uint8_t)*c;
        *p++ = ' ';
        p = put_number(p, (uint32_t)i);
        lengths[i] = (int)(p - names[i]);
    }
    uint8_t *text = malloc((size_t)many * 32 + 64), *p = text;
    for (int i = 0; i < many; i++) {
        int s = (int)(next() % 154);
        for (int k = 0; k < lengths[s]; k++) *p++ = names[s][k];
        *p++ = ';';
        int t = (int)(next() % 2001) - 1000;
        if (t < 0) {
            *p++ = '-';
            t = -t;
        }
        p = put_number(p, (uint32_t)(t / 10));
        *p++ = '.';
        *p++ = (uint8_t)(48 + t % 10);
        *p++ = '\n';
    }
    *size = p - text;
    return text;
}

static uint64_t ints(const uint8_t *p, int64_t size) {
    const uint8_t *end = p + size;
    uint64_t sum = 0;
    while (p < end) {
        uint64_t n = 0;
        uint32_t c;
        while ((c = (uint32_t)*p++ - 48) < 10) n = n * 10 + c;
        sum += n;
    }
    return sum;
}

// 16 bits at a time, from the lowest: 4 passes over the numbers
static void radix_sort(uint64_t *v, uint64_t *spare, int64_t many, uint32_t *counts) {
    for (int shift = 0; shift < 64; shift += 16) {
        memset(counts, 0, 65536 * sizeof(uint32_t));
        for (int64_t i = 0; i < many; i++) counts[(v[i] >> shift) & 65535]++;
        uint32_t at = 0;
        for (int d = 0; d < 65536; d++) {
            uint32_t n = counts[d];
            counts[d] = at;
            at += n;
        }
        for (int64_t i = 0; i < many; i++) {
            uint64_t x = v[i];
            spare[counts[(x >> shift) & 65535]++] = x;
        }
        uint64_t *t = v;
        v = spare;
        spare = t;
    }
}

typedef struct {
    const uint8_t *name;
    uint64_t hash;
    int64_t sum;
    int32_t length, count, low, high;
} Station;
static Station table[4096];

static int same(const uint8_t *a, const uint8_t *b, int32_t n) {
    int32_t i = 0;
    for (; i + 8 <= n; i += 8) {
        uint64_t x, y;
        memcpy(&x, a + i, 8);
        memcpy(&y, b + i, 8);
        if (x != y) return 0;
    }
    for (; i < n; i++)
        if (a[i] != b[i]) return 0;
    return 1;
}

static int csv(const uint8_t *p, int64_t size) {
    const uint8_t *end = p + size;
    int stations = 0;
    memset(table, 0, sizeof table);
    while (p < end) {
        const uint8_t *name = p;
        uint64_t hash = 0;
        uint8_t c;
        while ((c = *p) != ';') {
            hash = (hash ^ c) * 0x9E3779B97F4A7C15u;
            p++;
        }
        int32_t length = (int32_t)(p - name);
        p++;
        int minus = *p == '-';
        p += minus;
        int32_t t = 0;
        while (*p != '.') t = t * 10 + (*p++ - 48);
        t = t * 10 + (p[1] - 48);
        p += 3;
        if (minus) t = -t;
        uint32_t at = (uint32_t)(hash >> 52);
        Station *s = &table[at];
        while (s->count != 0 && !(s->hash == hash && s->length == length && same(s->name, name, length))) {
            at = (at + 1) & 4095;
            s = &table[at];
        }
        if (s->count == 0) {
            s->name = name;
            s->hash = hash;
            s->length = length;
            s->low = t;
            s->high = t;
            stations++;
        }
        s->count++;
        s->sum += t;
        if (t < s->low) s->low = t;
        if (t > s->high) s->high = t;
    }
    return stations;
}

int main(int argc, char **argv) {
    if (argc != 4) return 2;
    int passes = atoi(argv[3]);
    double from = 0, spent = 0;
    if (strcmp(argv[1], "ints") == 0) {
        int64_t size;
        uint8_t *text = made_ints(atoi(argv[2]), &size);
        uint64_t sum = 0;
        for (int i = 0; i <= passes; i++) {
            if (i == 1) from = now();
            sum += ints(text, size);
        }
        spent = now() - from;
        printf("sum=%llu", (unsigned long long)sum);
    } else if (strcmp(argv[1], "sort") == 0) {
        int64_t many = atoi(argv[2]);
        uint64_t *v = malloc(many * 8), *spare = malloc(many * 8), check = 0;
        uint32_t *counts = malloc(65536 * 4);
        for (int i = 0; i <= passes; i++) {
            for (int64_t k = 0; k < many; k++) {
                v[k] = next();
            }
            from = now();
            radix_sort(v, spare, many, counts);
            if (i > 0) spent += now() - from;
            for (int64_t k = 0; k < many; k++) check = check * 31 + v[k];
        }
        printf("check=%llu", (unsigned long long)check);
    } else if (strcmp(argv[1], "csv") == 0) {
        int64_t size;
        uint8_t *text = made_csv(atoi(argv[2]), &size);
        int stations = 0;
        for (int i = 0; i <= passes; i++) {
            if (i == 1) from = now();
            stations = csv(text, size);
        }
        spent = now() - from;
        int64_t count = 0, sum = 0, low = 0, high = 0;
        for (int i = 0; i < 4096; i++) {
            count += table[i].count;
            sum += table[i].sum;
            low += table[i].low;
            high += table[i].high;
        }
        printf("stations=%d count=%lld sum=%lld low=%lld high=%lld", stations, (long long)count, (long long)sum, (long long)low, (long long)high);
    } else return 2;
    printf("\n%.3f ms\n", spent / passes);
    return 0;
}
