/* Sorts, in C: the same twelve ways to sort as sorts.sf (and the other .sf files), to compare
 * with them. Run as it is, it shows each one at work on a row of bars; its demo sorts 2,000
 * numbers each way and prints how many moves each took.
 *
 *   watch:             gcc -o sorts sorts.c && ./sorts
 *   the demo:          gcc -DDEMO -o sorts sorts.c && ./sorts
 *   for timing:        gcc -O2 -DDEMO -DROUNDS=30 -o sorts sorts.c   (all of it 30 times)
 *   one sort's time:   gcc -O2 -DDEMO -DROUNDS=2000 -DONLY=3 -o sorts sorts.c   (3 is quick)
 *
 * The demo must print exactly what the Surf version's does (tests/demos.rs checks it). */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <unistd.h>
#endif

#ifdef DEMO
#define COUNT 2000
#define RANGE 1000
#define SEED 2024
#else
#define COUNT 48
#define RANGE 17
#define SEED ((int)time(0))
#endif
#define ROWS 16
#define BUCKETS 8
#define DIGIT_BITS 4
#define DIGITS 16
#define SMALL 8
#define SORTS 12
#define PAUSE_MS 700
#ifndef ROUNDS
#define ROUNDS 1
#endif

/* ---------------------------------------------------------------- the bars, and showing them */
static int bars[COUNT];
static int moves;
static const char *title;
static int frame_ms;

#ifdef _WIN32
static void start_terminal(void) {
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode = 0;
    GetConsoleMode(out, &mode);
    SetConsoleMode(out, mode | 4);
}
static void pause_ms(int ms) { Sleep(ms); }
#else
static void start_terminal(void) {}
static void pause_ms(int ms) { usleep(ms * 1000); }
#endif

/* the bars as a picture, those at `i` and `j` standing out */
static void draw(int i, int j) {
    char line[COUNT + 1];
    printf("\x1b[H%-10s %6d moves\n", title, moves);
    for (int row = ROWS; row >= 1; row--) {
        for (int col = 0; col < COUNT; col++) {
            if (bars[col] < row) line[col] = ' ';
            else if (col == i || col == j) line[col] = '@';
            else line[col] = '#';
        }
        line[COUNT] = 0;
        printf("%s\n", line);
    }
    fflush(0);
}

/* a move was made at bars `i` and `j` (-1: only at `i`) */
static void touched(int i, int j) {
    moves++;
#ifndef DEMO
    draw(i, j);
    pause_ms(frame_ms);
#endif
}

/* the two ways a sort changes what it sorts: `a` is the bars, or a part of them */
static void swap(int *a, int i, int j) {
    int t = a[i];
    a[i] = a[j];
    a[j] = t;
    touched((int)(a - bars) + i, (int)(a - bars) + j);
}
static void put(int *a, int i, int value) {
    a[i] = value;
    touched((int)(a - bars) + i, -1);
}

/* ---------------------------------------------------------------- bubble */
static void bubble_sort(int *a, int n) {
    for (int end = n - 1; end > 0; end--) {
        int swapped = 0;
        for (int i = 0; i < end; i++) {
            if (a[i] > a[i + 1]) {
                swap(a, i, i + 1);
                swapped = 1;
            }
        }
        if (!swapped) break;
    }
}

/* ---------------------------------------------------------------- insertion */
static void insertion_sort(int *a, int n) {
    for (int i = 1; i < n; i++) {
        int value = a[i];
        int j = i;
        while (j > 0 && a[j - 1] > value) {
            put(a, j, a[j - 1]);
            j--;
        }
        if (j != i) put(a, j, value);
    }
}

/* ---------------------------------------------------------------- selection */
static void selection_sort(int *a, int n) {
    for (int i = 0; i < n - 1; i++) {
        int least = i;
        for (int j = i + 1; j < n; j++) {
            if (a[j] < a[least]) least = j;
        }
        if (least != i) swap(a, i, least);
    }
}

/* ---------------------------------------------------------------- quick */
/* a[lo..=hi] split around one of its values: smaller ones before it, the rest after; where it is */
static int partition(int *a, int lo, int hi) {
    int mid = lo + (hi - lo) / 2;
    if (mid != hi) swap(a, mid, hi);
    int pivot = a[hi];
    int store = lo;
    for (int i = lo; i < hi; i++) {
        if (a[i] < pivot) {
            if (i != store) swap(a, i, store);
            store++;
        }
    }
    if (store != hi) swap(a, store, hi);
    return store;
}
static void quick_part(int *a, int lo, int hi) {
    while (lo < hi) {
        int at = partition(a, lo, hi);
        /* the shorter side by a call, the longer one here */
        if (at - lo < hi - at) {
            quick_part(a, lo, at - 1);
            lo = at + 1;
        } else {
            quick_part(a, at + 1, hi);
            hi = at - 1;
        }
    }
}
static void quick_sort(int *a, int n) { quick_part(a, 0, n - 1); }

/* ---------------------------------------------------------------- merge */
/* a[lo..hi) sorted: each half, then the two merged into `spare` and put back */
static void merge_part(int *a, int *spare, int lo, int hi) {
    if (hi - lo < 2) return;
    int mid = lo + (hi - lo) / 2;
    merge_part(a, spare, lo, mid);
    merge_part(a, spare, mid, hi);
    int *left = a + lo, *right = a + mid, *out = spare + lo;
    while (left < a + mid && right < a + hi) {
        if (*right < *left) *out++ = *right++;
        else *out++ = *left++;
    }
    while (left < a + mid) *out++ = *left++;
    while (right < a + hi) *out++ = *right++;
    for (int k = lo; k < hi; k++) put(a, k, spare[k]);
}
static void merge_sort(int *a, int n) {
    int *spare = malloc(n * sizeof(int));
    merge_part(a, spare, 0, n);
    free(spare);
}

/* ---------------------------------------------------------------- heap */
/* a[root] moved down among a[..end] until neither of its children is larger */
static void sift_down(int *a, int root, int end) {
    for (;;) {
        int child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 < end && a[child] < a[child + 1]) child++;
        if (a[root] >= a[child]) break;
        swap(a, root, child);
        root = child;
    }
}
static void heap_sort(int *a, int n) {
    for (int start = n / 2 - 1; start >= 0; start--) sift_down(a, start, n);
    for (int end = n - 1; end > 0; end--) {
        swap(a, 0, end);
        sift_down(a, 0, end);
    }
}

/* ---------------------------------------------------------------- counting */
static void counting_sort(int *a, int n) {
    int counts[RANGE];
    for (int value = 0; value < RANGE; value++) counts[value] = 0;
    for (int i = 0; i < n; i++) counts[a[i]]++;
    int at = 0;
    for (int value = 0; value < RANGE; value++) {
        for (int k = 0; k < counts[value]; k++) {
            put(a, at, value);
            at++;
        }
    }
}

/* ---------------------------------------------------------------- radix */
/* by each hexadecimal digit in turn, the last one first */
static void radix_sort(int *a, int n) {
    int *spare = malloc(n * sizeof(int));
    int largest = 0;
    for (int i = 0; i < n; i++) {
        if (a[i] > largest) largest = a[i];
    }
    for (int shift = 0; (largest >> shift) > 0; shift += DIGIT_BITS) {
        int starts[DIGITS];
        for (int d = 0; d < DIGITS; d++) starts[d] = 0;
        for (int i = 0; i < n; i++) starts[(a[i] >> shift) & (DIGITS - 1)]++;
        int at = 0;
        for (int d = 0; d < DIGITS; d++) {
            int count = starts[d];
            starts[d] = at;
            at += count;
        }
        for (int i = 0; i < n; i++) {
            int d = (a[i] >> shift) & (DIGITS - 1);
            spare[starts[d]] = a[i];
            starts[d]++;
        }
        for (int i = 0; i < n; i++) put(a, i, spare[i]);
    }
    free(spare);
}

/* ---------------------------------------------------------------- bucket */
/* the values dealt into BUCKETS buckets by size, then each bucket sorted by insertion */
static void bucket_sort(int *a, int n) {
    int *spare = malloc(n * sizeof(int));
    int starts[BUCKETS + 1];
    int next[BUCKETS];
    for (int b = 0; b <= BUCKETS; b++) starts[b] = 0;
    for (int i = 0; i < n; i++) starts[a[i] * BUCKETS / RANGE + 1]++;
    for (int b = 0; b < BUCKETS; b++) {
        starts[b + 1] += starts[b];
        next[b] = starts[b];
    }
    for (int i = 0; i < n; i++) {
        int b = a[i] * BUCKETS / RANGE;
        spare[next[b]] = a[i];
        next[b]++;
    }
    for (int i = 0; i < n; i++) put(a, i, spare[i]);
    for (int b = 0; b < BUCKETS; b++) insertion_sort(a + starts[b], starts[b + 1] - starts[b]);
    free(spare);
}

/* ---------------------------------------------------------------- shell */
/* insertion sort over values `gap` apart, for smaller and smaller gaps */
static void shell_sort(int *a, int n) {
    int gap = 1;
    while (gap < n / 3) gap = gap * 3 + 1;
    while (gap > 0) {
        for (int i = gap; i < n; i++) {
            int value = a[i];
            int j = i;
            while (j >= gap && a[j - gap] > value) {
                put(a, j, a[j - gap]);
                j -= gap;
            }
            if (j != i) put(a, j, value);
        }
        gap /= 3;
    }
}

/* ---------------------------------------------------------------- comb */
/* bubble sort over values `gap` apart, the gap shrinking to 1 */
static void comb_sort(int *a, int n) {
    int gap = n, swapped;
    do {
        gap = gap * 10 / 13;
        if (gap < 1) gap = 1;
        swapped = 0;
        for (int i = 0; i + gap < n; i++) {
            if (a[i] > a[i + gap]) {
                swap(a, i, i + gap);
                swapped = 1;
            }
        }
    } while (gap > 1 || swapped);
}

/* ---------------------------------------------------------------- intro */
/* quick sort that hands a short part to insertion sort, and a part it has split `depth` times
 * without finishing to heap sort */
static void intro_part(int *a, int lo, int hi, int depth) {
    while (hi - lo >= SMALL) {
        if (depth == 0) {
            heap_sort(a + lo, hi - lo + 1);
            return;
        }
        depth--;
        int at = partition(a, lo, hi);
        if (at - lo < hi - at) {
            intro_part(a, lo, at - 1, depth);
            lo = at + 1;
        } else {
            intro_part(a, at + 1, hi, depth);
            hi = at - 1;
        }
    }
    if (lo < hi) insertion_sort(a + lo, hi - lo + 1);
}
static void intro_sort(int *a, int n) {
    int depth = 0;
    for (int m = n; m > 1; m /= 2) depth++;
    intro_part(a, 0, n - 1, depth);
}

/* ---------------------------------------------------------------- all of them */
static const char *NAMES[SORTS] = {"bubble", "insertion", "selection", "quick", "merge", "heap", "counting", "radix", "bucket", "shell", "comb", "intro"};
/* how long each move is shown, in milliseconds: the fewer moves a sort makes, the longer */
static const int PACE[SORTS] = {10, 10, 80, 30, 20, 20, 80, 50, 40, 25, 35, 30};

static void sort_with(int which, int *a, int n) {
    if (which == 0) bubble_sort(a, n);
    else if (which == 1) insertion_sort(a, n);
    else if (which == 2) selection_sort(a, n);
    else if (which == 3) quick_sort(a, n);
    else if (which == 4) merge_sort(a, n);
    else if (which == 5) heap_sort(a, n);
    else if (which == 6) counting_sort(a, n);
    else if (which == 7) radix_sort(a, n);
    else if (which == 8) bucket_sort(a, n);
    else if (which == 9) shell_sort(a, n);
    else if (which == 10) comb_sort(a, n);
    else intro_sort(a, n);
}

/* random numbers that are the same on every system */
static int state;
static int below(int limit) {
    state = (state * 75 + 74) % 65537;
    return state % limit;
}

/* the numbers 1 to RANGE - 1 over and over, shuffled */
static void shuffled(int *a, int n) {
    for (int i = 0; i < n; i++) a[i] = 1 + i % (RANGE - 1);
    for (int i = n - 1; i > 0; i--) {
        int j = below(i + 1);
        int t = a[i];
        a[i] = a[j];
        a[j] = t;
    }
}

int main(void) {
    int unsorted[COUNT];
    int took[SORTS] = {0};
    int checksum = 0;
    state = SEED % 65537;
    shuffled(unsorted, COUNT);
#ifndef DEMO
    start_terminal();
    printf("\x1b[2J");
#endif
    for (int round = 0; round < ROUNDS; round++) {
        for (int which = 0; which < SORTS; which++) {
#ifdef ONLY
            if (which != ONLY) continue;
#endif
            for (int i = 0; i < COUNT; i++) bars[i] = unsorted[i];
            moves = 0;
            title = NAMES[which];
            frame_ms = PACE[which];
#ifndef DEMO
            draw(-1, -1);
            pause_ms(PAUSE_MS);
#endif
            sort_with(which, bars, COUNT);
#ifndef DEMO
            draw(-1, -1);
            pause_ms(PAUSE_MS);
#endif
            /* -1 for a sort that left two values the wrong way round */
            took[which] = moves;
            for (int i = 0; i < COUNT; i++) {
                if (i > 0 && bars[i - 1] > bars[i]) took[which] = -1;
                checksum = (checksum * 31 + bars[i]) % 1000003;
            }
            checksum = (checksum * 7 + moves) % 1000003;
        }
    }
    printf("%d numbers sorted twelve ways:\n", COUNT);
    for (int which = 0; which < SORTS; which++) printf("%-10s %8d moves\n", NAMES[which], took[which]);
    printf("Checksum %d\n", checksum);
    return 0;
}
