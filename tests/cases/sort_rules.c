// The same rules, each a function, with a merge sort (what's equal stays in its order).
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { int id; short small; unsigned count; int64_t far; char kind; int on; uint64_t big; } Item;
typedef int (*Rule)(const Item *, const Item *);

static uint64_t state = 1234567;
static int next(int below) { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return (int)((state >> 20) % below); }

static Item all[70000], v[70000], spare[70000];

static void sort(Item *from, int n, Item *room, Rule less) {
    if (n < 2) return;
    int half = n / 2;
    sort(from, half, room, less);
    sort(from + half, n - half, room, less);
    memcpy(room, from, half * sizeof(Item));
    int a = 0, b = half, to = 0;
    while (a < half) from[to++] = b < n && less(&from[b], &room[a]) ? from[b++] : room[a++];
}

static int by_small(const Item *a, const Item *b) { return a->small < b->small; }
static int by_small_down(const Item *a, const Item *b) { return b->small < a->small; }
static int by_count(const Item *a, const Item *b) { return a->count > b->count; }
static int by_far(const Item *a, const Item *b) { return a->far < b->far; }
static int by_far_down(const Item *a, const Item *b) { return a->far > b->far; }
static int by_big(const Item *a, const Item *b) { return a->big < b->big; }
static int by_big_down(const Item *a, const Item *b) { return a->big > b->big; }
static int by_top(const Item *a, const Item *b) { return a->big >> 60 < b->big >> 60; }
static int by_product(const Item *a, const Item *b) { return (unsigned)a->id * 777777777u < (unsigned)b->id * 777777777u; }
static int by_hundreds(const Item *a, const Item *b) { return a->id / 100 < b->id / 100; }
static int by_id_down(const Item *a, const Item *b) { return a->id > b->id; }
static int by_kind(const Item *a, const Item *b) { return a->kind != b->kind ? a->kind < b->kind : a->small > b->small; }
static int by_three(const Item *a, const Item *b) {
    if (a->on != b->on) return a->on > b->on;
    if (a->kind == b->kind) return a->small % 10 < b->small % 10;
    return b->kind < a->kind;
}
static int by_small_count(const Item *a, const Item *b) { return a->small < b->small || (a->small == b->small && a->count < b->count); }
static int by_count_kind(const Item *a, const Item *b) { return a->count < b->count || (!(b->count < a->count) && a->kind > b->kind); }
static int by_count_far(const Item *a, const Item *b) { return a->count == b->count ? a->far < b->far : a->count < b->count; }
static int by_float(const Item *a, const Item *b) { return a->small * 0.5 < b->small * 0.5; }
static int by_odd_one(const Item *a, const Item *b) { return a->small != b->small ? a->small < b->small : b->count == 0 && a->count != 0; }
static int by_last_digit(const Item *a, const Item *b) { return a->id % 10 < b->id % 10; }

int main(void) {
    Rule rules[19] = {by_small, by_small_down, by_count, by_far, by_far_down, by_big, by_big_down, by_top, by_product, by_hundreds, by_id_down, by_kind, by_three, by_small_count, by_count_kind, by_count_far, by_float, by_odd_one, by_last_digit};
    int sizes[4] = {150, 201, 5000, 70000};
    for (int s = 0; s < 4; s++) {
        int n = sizes[s];
        for (int i = 0; i < n; i++) {
            all[i].id = i;
            all[i].small = (short)(next(2000) - 1000);
            all[i].count = (unsigned)next(5) * 1000000000u;
            all[i].far = ((int64_t)next(1000) - 500) * 10000000000;
            all[i].kind = (char)('a' + next(20));
            all[i].on = next(2) == 1;
            all[i].big = state;
        }
        for (int r = 0; r < 19; r++) {
            if (s == 3 && r != 0 && r != 3 && r != 5 && r != 11 && r != 15 && r != 18) continue;
            memcpy(v, all, n * sizeof(Item));
            sort(v, n, spare, rules[r]);
            uint64_t sum = 0;
            for (int i = 0; i < n; i++) sum = sum * 1000003u + (uint64_t)v[i].id;
            printf("%d %d %d %llu\n", r + 1, v[0].id, v[n - 1].id, (unsigned long long)sum);
        }
    }
    return 0;
}
