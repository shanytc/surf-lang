// `malloc` and what goes with it, for programs of C on Windows (not with `--clib`, which takes the system's).
//
// Blocks of up to 32 KB are cut from spans of 64 KB, each of one size, in one range of addresses kept aside for them. A
// table at its start has 16 bytes for each 4 KB (a page): the size of the blocks that start there, and a list of those given
// back; so a block needs nothing of its own in front of it. `malloc` takes the blocks of one page after another, those it
// gives back to back being neighbours, and has the processor fetch the whole page as it comes to it. Bigger blocks are the
// system's, as are those Windows' own functions give (`_strdup`): told by their address, and given back to it.
//
// One made bigger than 1 MB (`realloc`: a text, a list that grows) gets 32 GB of addresses to itself, of which as much is memory
// as it has asked for: from then on it grows where it is, nothing is copied, and it's never there twice.
//
// Until the program starts a thread (see `__surf_heap_share`) nothing is locked. From then on there are sixteen heaps, each
// with a lock; a thread has the one its number says, and a block goes back to the one it's from.
typedef unsigned long long size_t;
void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *p, size_t size);
void free(void *p);
size_t _msize(void *p);
_Noreturn void abort(void);
void *memcpy(void *to, const void *from, size_t n);
void *memset(void *to, int c, size_t n);
void *VirtualAlloc(void *at, size_t size, unsigned how, unsigned may);
int VirtualFree(void *at, size_t size, unsigned how);
unsigned GetCurrentThreadId(void);
int SwitchToThread(void);
// (the processor is asked for what's there: see `strings.sf`)
void __sf_fetch(void *p);

#define MOST 32768
#define SIZES 105
#define HEAPS 16
#define RANGE 0x1000000000ull
#define SPAN 65536
// (where the first span is, after the table)
#define FIRST 0x10000000ull

typedef struct Kept { struct Kept *next; } Kept;
// A page: its blocks that were given back, the page after it in its heap's list of those with any, and (`what`) the size of
// its blocks, its heap in the next byte, and how many blocks were given back in the upper two (`ONE` each).
typedef struct Page { Kept *kept; unsigned next, what; } Page;
#define ONE 65536
static struct {
    char *range;
    // the range's bytes, or 0 where every block is looked at closely: before the first, and with threads
    size_t quick;
    // the blocks to give next, of each size
    Kept *kept[SIZES];
} __surf_heap;
// (`kept` is that with threads; `back` the pages with blocks given back; `at` where the next block is cut)
static struct Heap { Kept *kept[SIZES]; char *at[SIZES]; unsigned back[SIZES]; int lock; } __surf_heaps[HEAPS];
static struct { size_t next, made, table; int lock, threads, none; } __surf_spans;

#define ALONE 0x800000000ull
#define ALL_ALONE 32
#define LARGE 1048576
// The blocks that have addresses to themselves: where the first one's are, and of each how many bytes the program asked for
// (0: none there) and how many are memory. They don't all start at the same place in a page: arrays gone through side by side
// would be in each other's way.
static struct { char *range; int none; struct { size_t n, made; } of[ALL_ALONE]; } __surf_alone;
#define BEFORE(i) ((size_t)((i) & 15) * 4352)

// The sizes: 16, 16, 32, 48, ... 1024, then eight to each power of two.
static unsigned __surf_which(size_t n) {
    if (n <= 1024) return (unsigned)(n + 15) >> 4;
    unsigned last = (unsigned)n - 1, k = 0;
    while (last >> (k + 11)) k++;
    return 65 + k * 8 + (last >> (k + 7) & 7);
}
static size_t __surf_size(unsigned which) {
    if (which <= 64) return which ? which * 16 : 16;
    which -= 65;
    return (which % 8 + 9) << (which / 8 + 7);
}

static void __surf_lock_slow(int *lock) {
    while (__atomic_exchange_n(lock, 1, 2)) {
        for (int i = 0; __atomic_load_n(lock, 0); i++) {
            if (i > 100) SwitchToThread();
        }
    }
}
static void __surf_unlock(int *lock) { __atomic_store_n(lock, 0, 3); }

// Memory for what's at `at` in the range.
static int __surf_made(size_t at, size_t bytes) { return VirtualAlloc(__surf_heap.range + at, bytes, 0x1000, 4) != 0; }

static char *__surf_next_span_slow(void) {
    if (!__surf_heap.range) {
        char *range = __surf_spans.none ? 0 : VirtualAlloc(0, RANGE, 0x2000, 4);
        if (!range) {
            __surf_spans.none = 1;
            return 0;
        }
        __surf_spans.next = __surf_spans.made = FIRST;
        __surf_spans.table = FIRST >> 8;
        __surf_heap.range = range;
        if (!__surf_spans.threads) __surf_heap.quick = RANGE;
    }
    size_t next = __surf_spans.next;
    if (next == __surf_spans.made) {
        // (a quarter more at a time: 256 KB at least, 16 MB at most)
        size_t more = next - FIRST >> 2 & -SPAN;
        if (more < 4 * SPAN) more = 4 * SPAN;
        if (more > 16777216) more = 16777216;
        if (more > RANGE - next) more = RANGE - next;
        if (!more) return 0;
        while (__surf_spans.table < (next + more >> 8)) {
            if (!__surf_made(__surf_spans.table, SPAN)) return 0;
            __surf_spans.table += SPAN;
        }
        if (!__surf_made(next, more)) {
            more = SPAN;
            if (!__surf_made(next, more)) return 0;
        }
        __surf_spans.made += more;
    }
    __surf_spans.next = next + SPAN;
    return __surf_heap.range + next;
}

// The blocks that start in the next page of heap `heap`'s span of these, or of a new one: a list.
static Kept *__surf_cut_slow(unsigned heap, unsigned which) {
    size_t size = __surf_size(which);
    char *p = __surf_heaps[heap].at[which];
    size_t in = (size_t)p & (SPAN - 1);
    if (!in || in + size > SPAN) {
        if (__surf_spans.threads) __surf_lock_slow(&__surf_spans.lock);
        p = __surf_next_span_slow();
        if (__surf_spans.threads) __surf_unlock(&__surf_spans.lock);
        if (!p) return 0;
        in = 0;
    }
    Page *page = (Page *)__surf_heap.range + (p - __surf_heap.range >> 12);
    page->what = heap << 8 | which;
    Kept *first = (Kept *)p;
    size_t end = (in | 4095) + 1;
    for (;;) {
        in += size;
        if (in >= end || in + size > SPAN) break;
        ((Kept *)p)->next = (Kept *)(p + size);
        p += size;
    }
    // (memory that's new is 0: that's the last)
    __surf_heaps[heap].at[which] = p + size;
    return first;
}

// A block of `n` bytes, the size `which`, of heap `heap`, whose next ones are `kept`.
static void *__surf_take_slow(unsigned heap, unsigned which, size_t n, Kept **kept) {
    Kept *p = *kept;
    if (!p) {
        unsigned back = __surf_heaps[heap].back[which];
        if (back) {
            Page *page = (Page *)__surf_heap.range + back;
            __surf_heaps[heap].back[which] = page->next;
            p = page->kept;
            // (most of it is to be given: fetched at once, where each block says only where the next one is)
            if (which <= 16 && (page->what >> 16) * __surf_size(which) >= 2048) {
                char *line = __surf_heap.range + ((size_t)back << 12);
                for (int i = 0; i < 4096; i += 64) __sf_fetch(line + i);
            }
            page->kept = 0;
            page->what &= ONE - 1;
        } else {
            p = __surf_cut_slow(heap, which);
            if (!p) return malloc(n);
        }
    }
    *kept = p->next;
    return p;
}

static void *__surf_more_slow(size_t n) {
    if (n > MOST) return malloc(n);
    unsigned which = __surf_which(n);
    if (!__surf_spans.threads) return __surf_take_slow(0, which, n, &__surf_heap.kept[which]);
    unsigned heap = GetCurrentThreadId() >> 2 & HEAPS - 1;
    __surf_lock_slow(&__surf_heaps[heap].lock);
    void *p = __surf_take_slow(heap, which, n, &__surf_heaps[heap].kept[which]);
    __surf_unlock(&__surf_heaps[heap].lock);
    return p;
}

// Which of those block `p` is, or ALL_ALONE.
static size_t __surf_alone_slow(void *p) {
    size_t at = (char *)p - __surf_alone.range;
    return __surf_alone.range && at < ALONE * ALL_ALONE ? at / ALONE : ALL_ALONE;
}

static void __surf_let_go_slow(size_t i) {
    // (given back twice; and with no bytes `VirtualFree` takes all of them)
    if (!__surf_alone.of[i].made) abort();
    VirtualFree(__surf_alone.range + i * ALONE, __surf_alone.of[i].made, 0x4000);
    __surf_alone.of[i].made = 0;
    __atomic_store_n(&__surf_alone.of[i].n, 0, 3);
}

// Memory for `n` bytes of block `i` (an eighth more, 16 MB at most: one that grows a little at a time asks less often).
static int __surf_grown_slow(size_t i, size_t n) {
    size_t made = __surf_alone.of[i].made, all = BEFORE(i) + n;
    if (n > ALONE - LARGE) return 0;
    if (all > made) {
        size_t more = n >> 3;
        if (more > 16777216) more = 16777216;
        size_t to = all + more + 65535 & -65536;
        char *at = __surf_alone.range + i * ALONE + made;
        if (to > ALONE || !VirtualAlloc(at, to - made, 0x1000, 4)) {
            to = all + 4095 & -4096;
            if (!VirtualAlloc(at, to - made, 0x1000, 4)) return 0;
        }
        __surf_alone.of[i].made = to;
    }
    return 1;
}

// A block of the system's, or one of those alone, as `n` bytes.
static void *__surf_regrow_slow(void *p, size_t n) {
    size_t i = __surf_alone_slow(p);
    if (i < ALL_ALONE) {
        if (!n) {
            __surf_let_go_slow(i);
            return 0;
        }
        size_t had = __surf_alone.of[i].n;
        if (__surf_grown_slow(i, n)) {
            size_t need = BEFORE(i) + n + 65535 & -65536, made = __surf_alone.of[i].made;
            // (made much smaller: the rest goes back)
            if (need < made >> 1 && VirtualFree(__surf_alone.range + i * ALONE + need, made - need, 0x4000)) __surf_alone.of[i].made = need;
            __surf_alone.of[i].n = n;
            return p;
        }
        void *to = malloc(n);
        if (!to) return 0;
        memcpy(to, p, n < had ? n : had);
        __surf_let_go_slow(i);
        return to;
    }
    if (n <= LARGE || n > ALONE - LARGE || __surf_alone.none) return realloc(p, n);
    size_t had = _msize(p);
    if (n <= had) return realloc(p, n);
    if (__surf_spans.threads) __surf_lock_slow(&__surf_spans.lock);
    if (!__surf_alone.range) {
        __surf_alone.range = VirtualAlloc(0, ALONE * ALL_ALONE, 0x2000, 4);
        __surf_alone.none = !__surf_alone.range;
    }
    for (i = 0; i < ALL_ALONE && __atomic_load_n(&__surf_alone.of[i].n, 2); i++) {}
    if (__surf_alone.none) i = ALL_ALONE;
    if (i < ALL_ALONE) __surf_alone.of[i].n = n;
    if (__surf_spans.threads) __surf_unlock(&__surf_spans.lock);
    if (i == ALL_ALONE) return realloc(p, n);
    if (!__surf_grown_slow(i, n)) {
        __atomic_store_n(&__surf_alone.of[i].n, 0, 3);
        return realloc(p, n);
    }
    char *to = __surf_alone.range + i * ALONE + BEFORE(i);
    memcpy(to, p, had);
    free(p);
    return to;
}

// A block that isn't given back in the quick way: none, the system's, the first of its page, with threads, or one that was
// given back just now.
static void __surf_back_slow(void *p) {
    if (!p) return;
    size_t at = (char *)p - __surf_heap.range;
    if (!__surf_heap.range || at >= RANGE) {
        size_t i = __surf_alone_slow(p);
        if (i < ALL_ALONE) __surf_let_go_slow(i);
        else free(p);
        return;
    }
    Page *page = (Page *)__surf_heap.range + (at >> 12);
    struct Heap *heap = &__surf_heaps[page->what >> 8 & 255];
    if (__surf_spans.threads) __surf_lock_slow(&heap->lock);
    Kept *kept = page->kept;
    if (kept == p) abort();
    if (!kept) {
        unsigned *back = &heap->back[page->what & 255];
        page->next = *back;
        *back = (unsigned)(at >> 12);
    }
    ((Kept *)p)->next = kept;
    page->kept = p;
    page->what += ONE;
    if (__surf_spans.threads) __surf_unlock(&heap->lock);
}

void *__surf_malloc(size_t n) {
    if (n <= 1024) {
        Kept **kept = &__surf_heap.kept[(unsigned)(n + 15) >> 4], *p = *kept;
        if (p) {
            *kept = p->next;
            return p;
        }
    }
    return __surf_more_slow(n);
}

void __surf_free(void *p) {
    size_t at = (char *)p - __surf_heap.range;
    if (at < __surf_heap.quick) {
        Page *page = (Page *)__surf_heap.range + (at >> 12);
        Kept *kept = page->kept;
        if (kept && kept != p) {
            ((Kept *)p)->next = kept;
            page->kept = p;
            page->what += ONE;
            return;
        }
    }
    __surf_back_slow(p);
}

void *__surf_calloc(size_t count, size_t size) {
    size_t n = count * size;
    if ((count | size) >> 32 || n > MOST) return calloc(count, size);
    void *p = __surf_malloc(n);
    return p ? memset(p, 0, n) : p;
}

// The bytes block `p` has if it's one of these, or 0.
static size_t __surf_held(void *p) {
    size_t at = (char *)p - __surf_heap.range;
    if (!__surf_heap.range || at >= RANGE) return 0;
    return __surf_size(((Page *)__surf_heap.range + (at >> 12))->what & 255);
}

void *__surf_realloc(void *p, size_t n) {
    if (!p) return __surf_malloc(n);
    size_t held = __surf_held(p);
    if (!held) return __surf_regrow_slow(p, n);
    if (!n) {
        __surf_free(p);
        return 0;
    }
    // (one that's to be much smaller moves)
    if (n <= held && n >= held >> 1) return p;
    void *to = __surf_malloc(n);
    if (!to) return 0;
    memcpy(to, p, n < held ? n : held);
    __surf_free(p);
    return to;
}

size_t __surf__msize(void *p) {
    size_t held = __surf_held(p);
    size_t i = __surf_alone_slow(p);
    return held ? held : i < ALL_ALONE ? __surf_alone.of[i].n : _msize(p);
}

void *__surf__expand(void *p, size_t n) {
    void *_expand(void *, size_t);
    size_t held = __surf_held(p);
    size_t i = __surf_alone_slow(p);
    if (i < ALL_ALONE) return n && __surf_grown_slow(i, n) ? (__surf_alone.of[i].n = n, p) : 0;
    return !held ? _expand(p, n) : n <= held ? p : 0;
}

// The program is about to start a thread, or to do something that may: from now on each heap is locked.
void __surf_heap_share(void) {
    if (__surf_spans.threads) return;
    __surf_spans.threads = 1;
    __surf_heap.quick = 0;
    for (int i = 0; i < SIZES; i++) {
        __surf_heaps[0].kept[i] = __surf_heap.kept[i];
        __surf_heap.kept[i] = 0;
    }
}
