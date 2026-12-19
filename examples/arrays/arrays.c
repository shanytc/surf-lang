/* Arrays: the same work as arrays.sf, with each of its arrays' functions written by hand in C
 * (and its numbers sorted with the C library's qsort): shuffling machines that cut a deck,
 * swap cards a gap apart and turn it over until it's back in order; numbers sorted and
 * searched; and players' records sorted by a key, keeping equal keys in their order.
 *
 *   build it:          gcc -O2 arrays.c -o arrays
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what arrays.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifdef DEMO
#define DECK 20
#define MACHINES 6
#define N 60
#define TIMES 30
#define PLAYERS 40
#define SEASONS 10
#else
#define DECK 52
#define MACHINES 40
#define N 500
#define TIMES 600
#define PLAYERS 400
#define SEASONS 120
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif
#define LIMIT 3000

typedef struct {
    int id;
    int score;
    int age;
} Player;

static unsigned seed = 2024;
static int checksum = 0;

static unsigned next(void) {
    seed = seed * 1664525u + 1013904223u;
    return seed >> 8;
}

static void reverse(int *a, int n) {
    for (int i = 0, j = n - 1; i < j; i++, j--) {
        int t = a[i];
        a[i] = a[j];
        a[j] = t;
    }
}

static void rotate_left(int *a, int n, int k) {
    int spare[DECK];
    memcpy(spare, a, k * sizeof(int));
    memmove(a, a + k, (n - k) * sizeof(int));
    memcpy(a + n - k, spare, k * sizeof(int));
}

static int index_of(const int *a, int n, int x) {
    for (int i = 0; i < n; i++)
        if (a[i] == x) return i;
    return -1;
}

static int count_of(const int *a, int n, int x) {
    int found = 0;
    for (int i = 0; i < n; i++) found += a[i] == x;
    return found;
}

static void shuffles(int show) {
    int start[DECK], deck[DECK];
    for (int i = 0; i < DECK; i++) start[i] = i;
    int total = 0;
    for (int m = 1; m < MACHINES + 1; m++) {
        memcpy(deck, start, sizeof deck);
        int cut = m % (DECK - 1) + 1;
        int gap = m % 3 + 1;
        int rounds = 0, tracked = 0;
        while (rounds < LIMIT) {
            rotate_left(deck, DECK, cut);
            for (int i = 0; i + gap < DECK; i += 2 * gap) {
                int t = deck[i];
                deck[i] = deck[i + gap];
                deck[i + gap] = t;
            }
            if (rounds % 2 == 1) reverse(deck, DECK);
            rounds++;
            tracked += index_of(deck, DECK, 0);
            if (memcmp(deck, start, sizeof deck) == 0) break;
        }
        total += rounds;
        checksum += rounds * m + tracked;
        if (show && m <= 3) printf("Machine %d: back in order after %d rounds, card 0's places adding up to %d\n", m, rounds, tracked);
    }
    if (show) printf("Shuffles: %d machines, %d rounds in all\n", MACHINES, total);
}

static int compare_ints(const void *x, const void *y) {
    int a = *(const int *)x, b = *(const int *)y;
    return (a > b) - (a < b);
}

static void sorting(int show) {
    static int a[N];
    int found = 0, places = 0, middles = 0;
    for (int t = 0; t < TIMES; t++) {
        for (int i = 0; i < N; i++) a[i] = (int)(next() % 100000);
        qsort(a, N, sizeof(int), compare_ints);
        for (int q = 0; q < 20; q++)
            if (index_of(a, N, (int)(next() % 100000)) >= 0) found++;
        places += index_of(a, N, a[t % N]);
        middles += a[N / 2] % 1000 + count_of(a, N, a[0]);
    }
    checksum += found + places + middles;
    if (show) printf("Numbers: %d times %d sorted; %d of %d looked for were there, first places adding up to %d, middles %d\n", TIMES, N, found, TIMES * 20, places, middles);
}

static int by_score(const Player *p) { return p->score; }
static int by_age(const Player *p) { return p->age; }

/* smallest key first, equal keys in their order (a merge sort) */
static void sort_players(Player *a, Player *spare, int from, int to, int (*key)(const Player *)) {
    if (to - from <= 12) {
        for (int i = from + 1; i < to; i++)
            for (int j = i; j > from && key(&a[j]) < key(&a[j - 1]); j--) {
                Player t = a[j];
                a[j] = a[j - 1];
                a[j - 1] = t;
            }
        return;
    }
    int middle = from + (to - from) / 2;
    sort_players(a, spare, from, middle, key);
    sort_players(a, spare, middle, to, key);
    int l = from, r = middle, out = from;
    while (l < middle || r < to) {
        if (r >= to || (l < middle && !(key(&a[r]) < key(&a[l])))) spare[out++] = a[l++];
        else spare[out++] = a[r++];
    }
    memcpy(&a[from], &spare[from], (to - from) * sizeof(Player));
}

static void records(int show) {
    static Player players[PLAYERS], spare[PLAYERS];
    for (int i = 0; i < PLAYERS; i++) {
        players[i].id = i;
        players[i].score = (int)(next() % 1000);
        players[i].age = (int)(next() % 50) + 18;
    }
    int best = 0, oldest = 0, stars = 0;
    for (int season = 0; season < SEASONS; season++) {
        sort_players(players, spare, 0, PLAYERS, by_score);
        best += players[PLAYERS - 1].id;
        sort_players(players, spare, 0, PLAYERS, by_age);
        oldest += players[PLAYERS - 1].id + players[0].id;
        for (int i = 0; i < PLAYERS; i++)
            if (players[i].score > 990) {
                stars++;
                break;
            }
        for (int i = 0, j = PLAYERS - 1; i < j; i++, j--) {
            Player t = players[i];
            players[i] = players[j];
            players[j] = t;
        }
        for (int i = 0; i < PLAYERS; i++) players[i].score = (players[i].score * 7 + i + season) % 1000;
    }
    checksum += best + oldest + stars;
    if (show) printf("Players: %d over %d seasons; the best's ids add up to %d, the oldest's and youngest's to %d; %d seasons with a star\n", PLAYERS, SEASONS, best, oldest, stars);
}

int main(void) {
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == ROUNDS - 1;
        seed = 2024;
        checksum = 0;
        shuffles(show);
        sorting(show);
        records(show);
        if (show) printf("Checksum: %d\n", checksum);
    }
    return 0;
}
