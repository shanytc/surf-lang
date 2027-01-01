// C's `qsort` for values of one size and one comparison, both known: made by `sorts.rs`, which puts a name in the place of each
// `@`, and in front of this the values' type `T@`, `LESS(p, q)`, and where the comparison is of whole numbers or floats alone
// `KEYED`, with a value's key (`key@`: less for one that goes before another, the same for two that are as good) and whether
// these values' keys say what the comparison does (`fits@`).
typedef unsigned long long size_t;
void *malloc(size_t);
void free(void *);
void *memcpy(void *, const void *, size_t);
void *memset(void *, int, size_t);

#ifdef KEYED
// By their keys' digits: no two are compared but to put right what little those leave. The steps are those of `arrays.sf`'s
// `array_radix`; values that are as good may end up in any order among themselves, as C has it.
static void radix@(T@ *a, T@ *spare, size_t n);
// In order but for a few: those are taken out, put in order, and put back.
static int nearly@(T@ *a, T@ *spare, size_t n) {
    size_t kept = 1, out = 0, row = 0, i = 1;
    while (i < n) {
        Key v = key@(&a[i]);
        if (kept == 0 || key@(&a[kept - 1]) <= v) { a[kept++] = a[i]; row = 0; }
        else if (out * 8 > i + 512) break;
        else if (row == 0 && kept > 1 && key@(&a[kept - 2]) <= v) { spare[out++] = a[kept - 1]; a[kept - 1] = a[i]; }
        else if (row == 8) {
            i -= 8; out -= 8; row = 0;
            Key most = key@(&a[i]);
            for (int k = 1; k < 8; k++) { Key o = key@(&a[i + k]); if (o > most) most = o; }
            // (no more than there's room for: the next round ends it then)
            while (kept > 0 && out * 8 <= i + 512 && key@(&a[kept - 1]) > most) spare[out++] = a[--kept];
            continue;
        } else { spare[out++] = a[i]; row++; }
        i++;
    }
    if (out * 8 > i + 512) { memcpy(a + kept, spare, out * sizeof(T@)); return 0; }
    radix@(spare, a + kept, out);
    size_t to = n;
    while (out > 0) {
        to--;
        if (kept > 0 && key@(&a[kept - 1]) > key@(&spare[out - 1])) a[to] = a[--kept];
        else a[to] = spare[--out];
    }
    return 1;
}
static void pass@(T@ *from, T@ *to, size_t n, int shift, unsigned mask, unsigned *places) {
    for (size_t i = 0; i < n; i++) { unsigned k = (unsigned)(key@(&from[i]) >> shift) & mask; to[places[k]++] = from[i]; }
}
static void part@(T@ *a, T@ *spare, size_t n, int high) {
    unsigned counts[4096];
    int width = n > 1024 ? 11 : 8; unsigned size = 1u << width, *upper = counts + size, mask = size - 1;
    memset(counts, 0, 8 * size);
    int low = high > 2 * width ? high - 2 * width : 0;
    for (size_t i = 0; i < n; i++) { unsigned both = (unsigned)(key@(&a[i]) >> low); counts[both & mask]++; upper[both >> width & mask]++; }
    unsigned before = 0, under = 0;
    for (unsigned k = 0; k < size; k++) { unsigned here = counts[k]; counts[k] = before; before += here; unsigned there = upper[k]; upper[k] = under; under += there; }
    pass@(a, spare, n, low, mask, counts);
    pass@(spare, a, n, low + width, mask, upper);
    if (low == 0) return;
    size_t moves = 0;
    Key last = key@(&a[0]);
    for (size_t i = 1; i < n; i++) {
        Key k = key@(&a[i]);
        if (k >= last) { last = k; continue; }
        T@ v = a[i]; size_t j = i;
        while (j > 0 && k < key@(&a[j - 1])) { a[j] = a[j - 1]; j--; moves++; }
        a[j] = v;
        if (moves >= n) break;
    }
    if (moves < n) return;
    size_t from = 0;
    for (size_t i = 1; i <= n; i++)
        if (i == n || key@(&a[i]) >> low != key@(&a[from]) >> low) { if (i - from > 1) radix@(a + from, spare, i - from); from = i; }
}
static void split@(T@ *a, T@ *spare, size_t n, int shift) {
    size_t next[256], end[256];
    memset(next, 0, sizeof next); memset(end, 0, sizeof end);
    size_t half = n >> 1; T@ *second = a + half;
    for (size_t i = 0; i < half; i++) { next[key@(&a[i]) >> shift & 255]++; end[key@(&second[i]) >> shift & 255]++; }
    if (n & 1) next[key@(&a[n - 1]) >> shift & 255]++;
    size_t at = 0;
    for (int k = 0; k < 256; k++) { size_t here = next[k] + end[k]; next[k] = at; at += here; end[k] = at; }
    for (int left = 1; left;) {
        left = 0;
        for (int k = 0; k < 256; k++) {
            size_t stop = end[k], mine = next[k];
            for (size_t i = mine; i < stop; i++) {
                unsigned to = (unsigned)(key@(&a[i]) >> shift) & 255;
                T@ v = a[i];
                if (to == k) { a[i] = a[mine]; a[mine++] = v; }
                else { size_t t = next[to]++; a[i] = a[t]; a[t] = v; }
            }
            next[k] = mine;
            left |= mine < stop;
        }
    }
    size_t from = 0;
    for (int k = 0; k < 256; k++) {
        size_t many = end[k] - from;
        if (many > 65536) radix@(a + from, spare, many);
        else if (many > 1 && shift > 0) part@(a + from, spare, many, shift);
        from = end[k];
    }
}
static void radix@(T@ *a, T@ *spare, size_t n) {
    if (n >= 400 && nearly@(a, spare, n)) return;
    size_t done = 1;
    while (done < n && key@(&a[done - 1]) <= key@(&a[done])) done++;
    if (done >= n) return;
    if (n <= 40) {
        for (size_t i = done; i < n; i++) {
            T@ v = a[i]; Key k = key@(&a[i]); size_t j = i;
            while (j > 0 && k < key@(&a[j - 1])) { a[j] = a[j - 1]; j--; }
            a[j] = v;
        }
        return;
    }
    Key first = key@(&a[0]), varied = 0;
    for (size_t i = 0; i < n; i++) varied |= key@(&a[i]) ^ first;
    int high = 0;
    while (high < 64 && varied >> high) high++;
    if (n > 65536) split@(a, spare, n, high > 8 ? high - 8 : 0);
    else part@(a, spare, n, high);
}
#endif

// One after another put where it goes among those before it.
static void few@(T@ *a, size_t n) {
    for (size_t i = 1; i < n; i++) {
        if (!LESS(&a[i], &a[i - 1])) continue;
        T@ v = a[i];
        size_t j = i;
        do { a[j] = a[j - 1]; j--; } while (j > 0 && LESS(&v, &a[j - 1]));
        a[j] = v;
    }
}

// In order at `a`, or (`over`) at `spare`: the two halves, each in order at the other of these, put together from both ends at
// once. Neither can run out before the two meet, and which half is next is worked out without a jump.
static void merge@(T@ *a, T@ *spare, size_t n, int over) {
    if (n <= 12) {
        few@(a, n);
        if (over) memcpy(spare, a, n * sizeof(T@));
        return;
    }
    size_t half = n / 2;
    merge@(a, spare, half, !over);
    merge@(a + half, spare + half, n - half, !over);
    T@ *from = over ? a : spare, *to = over ? spare : a;
    T@ *l = from, *r = from + half, *lend = r - 1, *rend = from + n - 1, *back = to + n - 1;
    if (!LESS(r, lend)) {
        memcpy(to, from, n * sizeof(T@));
        return;
    }
    for (size_t k = 0; k < half; k++) {
        int second = LESS(r, l);
        *to++ = *(second ? r : l);
        r += second;
        l += 1 - second;
        int first = LESS(rend, lend);
        *back-- = *(first ? lend : rend);
        lend -= first;
        rend -= 1 - first;
    }
    if (n & 1) *to = *(l <= lend ? l : r);
}

// Where there's no memory for that: by a heap, the values where they are.
static void down@(T@ *a, size_t i, size_t n) {
    T@ v = a[i];
    for (;;) {
        size_t k = 2 * i + 1;
        if (k >= n) break;
        if (k + 1 < n && LESS(&a[k], &a[k + 1])) k++;
        if (!LESS(&v, &a[k])) break;
        a[i] = a[k];
        i = k;
    }
    a[i] = v;
}
static void in_place_slow@(T@ *a, size_t n) {
    for (size_t i = n / 2; i > 0;) down@(a, --i, n);
    while (n > 1) {
        T@ v = a[--n];
        a[n] = a[0];
        a[0] = v;
        down@(a, 0, n);
    }
}

void __surf_sort_@(void *first, size_t n) {
    T@ *a = first;
    if (n <= 12) {
        few@(a, n);
        return;
    }
    size_t room = n;
#ifdef KEYED
    int keyed = fits@(a, n);
    if (keyed) {
        // (for the largest part that isn't split again, and those out of place in values nearly in order)
        room = n / 8 + 80;
        if (room < 65536) room = n < 65536 ? n : 65536;
    }
#endif
    T@ here[1024 / sizeof(T@)];
    T@ *spare = room * sizeof(T@) <= 1024 ? here : malloc(room * sizeof(T@));
    if (!spare) {
        in_place_slow@(a, n);
        return;
    }
#ifdef KEYED
    if (keyed) radix@(a, spare, n);
    else
#endif
    merge@(a, spare, n, 0);
    if (spare != here) free(spare);
}
