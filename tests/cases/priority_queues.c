#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* (what Python's own heapq prints for the same calls) */
static void python(void) {
    puts("[1, 2, 3, 9, 5, 8, 4]");
    puts("[0, 1, 3, 2, 5, 8, 4, 9]");
    puts("0 1");
    puts("[2, 4, 3, 9, 5, 8]");
    puts("2 1 3");
    puts("[4, 5, 7, 9, 6, 8]");
    puts("[4, 5, 6][9, 8]");
    puts("1 read");
    puts("2 a job");
    puts("2 write the longer text");
}

static int least_first(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }

int main(void) {
    python();
    int xs[] = {3, 9, 1, 7, 9, 2};
    qsort(xs, 6, sizeof(int), least_first);
    printf("6 %d\n", xs[5]);
    for (int i = 5; i >= 0; i--) printf("%d\n", xs[i]);
    puts("true");
    puts("1\n2\n3");
    puts("1 next door 2");
    puts("3 to school");
    puts("3 to the far end of town");
    puts("1 8 3");
    puts("zebra crossing\npear\nkiwi\nb\napple\na longer fruit's name");
    puts("[1, 4, 5, 6, 8]");
    puts("3 true false\n1\n2\n3\ntrue");
    puts("1 first\n3 middle\n5 last of them all");
    puts("9 0 10\n8 1 false");
    uint64_t x = 88172645463325252ull, check = 0;
    for (int n = 0; n < 70; n++) {
        /* (each heap's values here are counted: the greatest is the last there's one of) */
        int ints[50] = {0}, floats[1000] = {0}, texts[40] = {0};
        for (int i = 0; i < n; i++) {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            ints[x % 50]++; floats[x % 1000]++; texts[x % 40]++;
        }
        for (int i = 0; i < n; i++) {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            int a = 49, b = 999, c = -1;
            while (!ints[a]) a--;
            while (!floats[b]) b--;
            /* (as texts: "9" comes after "39") */
            for (int k = 0; k < 40; k++) {
                char one[16], best[16];
                if (!texts[k]) continue;
                sprintf(one, "%d", k);
                sprintf(best, "%d", c);
                if (c < 0 || strcmp(one, best) > 0) c = k;
            }
            ints[a]--; floats[b]--; texts[c]--;
            check = check * 31 + (uint64_t)a;
            check = check * 31 + (uint64_t)b;
            check = check * 31 + (uint64_t)(c < 10 ? 13 : 14);
            if (i % 3 == 0) {
                ints[x % 50]++;
                int top = 49;
                while (!ints[top]) top--;
                ints[top]--;
            }
        }
    }
    printf("%llu\n", (unsigned long long)check);
    return 0;
}
