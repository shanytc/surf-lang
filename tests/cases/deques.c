#include <stdio.h>
#include <string.h>
#include <stdlib.h>

static unsigned seed = 1;
static int draw(int n) {
    seed = seed * 1664525u + 1013904223u;
    return (int)((seed >> 8) % (unsigned)n);
}

typedef struct { int value; char text[32]; } Item;
static Item all[8000];
static int n;

static void put(int at, int i, const char *form) {
    memmove(all + at + 1, all + at, (size_t)(n - at) * sizeof(Item));
    all[at].value = i;
    sprintf(all[at].text, form, i);
    n++;
}

static Item take(int at) {
    Item x = all[at];
    memmove(all + at, all + at + 1, (size_t)(n - at - 1) * sizeof(Item));
    n--;
    return x;
}

static void randomly(int most) {
    unsigned h = 0;
    n = 0;
    for (int i = 0; i < 6000; i++) {
        int what = draw(20);
        if ((i / 1000) % 2 == 1) what = 19 - what;
        if (what < 4 || n == 0) {
            put(n, i, "word number %d");
        } else if (what < 8 && n < most) {
            put(0, i, "w%d");
        } else if (what == 8) {
            put(draw(n), i, "%d");
        } else if (what == 9) {
            int k = draw(2 * n) - n;
            k = ((k % n) + n) % n;
            for (int j = 0; j < k; j++) {
                Item x = take(n - 1);
                put(0, 0, "%d");
                all[0] = x;
            }
        } else if (what == 10) {
            Item x = take(draw(n));
            h = h * 31 + (unsigned)x.value;
            h += (unsigned)strlen(x.text);
        } else if (what == 11) {
            int a = draw(n), b = draw(n);
            Item x = all[a];
            all[a] = all[b];
            all[b] = x;
        } else {
            Item x = take(what < 16 ? n - 1 : 0);
            h = h * 31 + (unsigned)x.value;
            h += (unsigned)strlen(x.text);
        }
        if (i % 500 == 0) {
            for (int j = 0; j < n; j++) h = h * 33 + (unsigned)all[j].value;
            for (int j = 0; j < n; j++) h = h * 33 + (unsigned)strlen(all[j].text) + (unsigned)all[j].text[strlen(all[j].text) - 1];
            printf("%d %d %d %u\n", i, n, n, h);
        }
    }
}

int main(void) {
    puts("deque([0, 1, 2]) 3\n0 2\n1\nempty");
    puts("deque([6, 7, 3, 4, 5])\ndeque([7, 3, 4, 5, 6])\ndeque([6, 7, 3, 4, 5])\n6 5 7");
    puts("deque([6, 42, 3, 4, 15, 100]) true false 70 6");
    puts("deque([9, 8, 6, 42, 3, 4, 15, 100, 1, 2])");
    puts("deque([9, 77, 8, 6, 3, 4, 15, 100, 1, 2]) 1 1");
    puts("deque([2, 1, 100, 15, 4, 3, 6, 8, 77, 9])");
    puts("deque([]) 10 true false");
    puts("deque([7, 8, 9], maxlen=3)\ndeque([5, 7, 8], maxlen=3)");
    puts("deque([\"a longer text than seven\", \"c\", \"d\", \"e\"], maxlen=4) c");
    puts("0 a longer text than seven\n1 c\n2 d\n3 e");
    puts("deque([\"x\", \"a longer text than seven\", \"c\", \"d\", \"e\"]) 5");
    puts("3\n7\n11");
    puts("[0, 1, 2] 3\nSome(0) Some(2)\n1270 1");
    puts("true false 4256\ntrue None");
    puts("1 first\n2 second, a longer one\n3 first!\n4 second, a longer one!");
    puts("[3, 4, 5, 1, 2]\n[2, 3, 4, 5, 1]\n[1, 3, 4, 5]\nSome(1)\n[3, 9, 4, 5]\n9\n0\n1 1\n2");
    puts("1 3 3\n1 2 3 \n16 9 4 1 0 \n3 4 5 6 7 6 8 10 12 14 | 8 12 10 12\n3 4");
    puts("2 3 4 deque([5])");
    randomly(1000000);
    randomly(8);
    return 0;
}
