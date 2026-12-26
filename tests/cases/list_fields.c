#include <stdio.h>
#include <string.h>
#include <stdint.h>
typedef struct { int64_t id, price; int count; uint8_t kind; int on; double share; char name[8]; int16_t last; } Item;
static Item items[64];
static int len, seen;
static int look(int k) { seen++; items[k].price += 1000; return k; }
static void fill(int n) {
    for (int k = 0; k < n; k++) {
        Item o = {.id = (int64_t)k * 3, .price = k * 7 % 50, .count = k % 5 - 2, .kind = k * 37 % 256, .on = k % 2 == 0, .share = k * 0.5, .last = -k};
        sprintf(o.name, "n%d", k);
        items[len++] = o;
    }
}
static void sums(void) {
    int64_t total = 0, less = 0; int bits = 0, n = 0; double part = 0;
    for (int i = 0; i < len; i++) {
        Item o = items[i];
        if (o.kind > 100) total += o.price * o.count;
        if (o.count < 0) less -= o.id + o.price;
        if (o.on) bits += o.kind; else n += o.last;
        if (o.count == 2) part += o.share;
        if (o.on && o.kind < 90) n += 1;
    }
    printf("%lld %lld %d %d %d\n", (long long)total, (long long)less, bits, n, (int)(part * 100.0));
}
static void changing(void) {
    int k = 0; int64_t total = 0;
    for (int i = 0; i < len; i++) {
        Item o = items[i];
        int64_t before = o.price;
        look(k);
        total += o.price * 2 - before;
        items[k].count = 9;
        total += o.count;
        if (o.on) { items[k].price = 1; total += o.price; }
        k++;
    }
    printf("%lld %d %lld %lld %d\n", (long long)total, seen, (long long)items[3].price, (long long)items[2].price, items[4].count);
}
static int64_t worth(Item o) { return o.price + o.count; }
static void copies(void) {
    int64_t total = 0; char text[64] = "";
    for (int i = 0; i < len; i++) { Item o = items[i]; o.price += 5; total += o.price; }
    for (int i = 0; i < len; i++) { Item o = items[i]; total += worth(o); if (o.id < 9) strcat(text, o.name); }
    for (int i = 0; i < 3; i++) {
        Item o = items[i];
        items[i].id = 100;
        printf("%lld %d %lld\n", (long long)o.id, o.last, (long long)items[i].id);
    }
    printf("%lld %s\n", (long long)total, text);
}
static void walks(int n) {
    int64_t total = 0;
    for (int i = 0; i < n; i += 3) total += items[i].price;
    for (int j = n - 1; j >= 0; j--) total = total * 3 % 1000003 + items[j].id;
    for (int a = 0; a < n; a++) {
        for (int b = 0; b < n; b++) if (items[a].count == items[b].count) total += items[b].kind;
        if (total % 7 == 0) break;
    }
    for (int a = 0; a < len; a++) for (int b = 0; b < len; b++) if (items[a].kind < items[b].kind) total += items[b].count;
    printf("%lld\n", (long long)total);
}
int main(void) {
    sums(); fill(40); sums(); changing(); sums(); copies(); walks(len);
    int none = 0;
    for (int i = 0; i < len; i++) if (items[i].price < 0) none += items[i].count;
    printf("%d\n", none);
    return 0;
}
