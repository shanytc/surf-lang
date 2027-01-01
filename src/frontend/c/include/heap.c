// `malloc` and what goes with it, for programs of C on Windows (not with `--clib`, which takes the system's).
//
// Blocks of up to 32 KB are cut from spans of 64 KB, each of one size, in one range of addresses kept aside for them. A
// table at its start has 16 bytes for each 4 KB (a page): the size of the blocks that start there, and a list of those given
// back; so a block needs nothing of its own in front of it. `malloc` takes the blocks of one page after another, those it
// gives back to back being neighbours, and has the processor fetch the whole page as it comes to it. Bigger blocks are the
// system's, as are those Windows' own functions give (`_strdup`): told by their address, and given back to it.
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

// A block that isn't given back in the quick way: none, the system's, the first of its page, with threads, or one that was
// given back just now.
static void __surf_back_slow(void *p) {
    if (!p) return;
    size_t at = (char *)p - __surf_heap.range;
    if (!__surf_heap.range || at >= RANGE) {
        free(p);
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
    if (!held) return realloc(p, n);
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
    return held ? held : _msize(p);
}

void *__surf__expand(void *p, size_t n) {
    void *_expand(void *, size_t);
    size_t held = __surf_held(p);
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
