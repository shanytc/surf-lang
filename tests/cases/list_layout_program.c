#include <stdio.h>
#include <string.h>
typedef struct { long long id, price; int customer, quantity; long long created; unsigned char region, open; long long weight, note; } Order;
typedef struct { Order at[200]; int n; } List;
static List orders, mine;

static void add(List *l, Order o) { l->at[l->n++] = o; }
static void fill(List *l, int n, int first) {
    for (int k = 0; k < n; k++) {
        Order o = {first + k, (long long)(k % 90) * 25, k % 13, k % 7, 5, k % 5, k % 3 == 0, 0, 0};
        add(l, o);
    }
}
static long long worth(const List *l) {
    long long total = 0;
    for (int i = 0; i < l->n; i++) total += l->at[i].price * l->at[i].quantity;
    return total;
}
static long long global_worth(int least) {
    long long total = 0;
    for (int i = 0; i < orders.n; i++) if (orders.at[i].quantity >= least) total += orders.at[i].price;
    return total;
}
static void change(List *l, int at, int by) {
    l->at[at].quantity += by;
    l->at[at].note = l->at[at].id * 2;
    if (by > 0) change(l, at + 1, by - 1);
}
static void show(const char *name, const List *l, int at) {
    const Order *o = &l->at[at < 0 ? l->n + at : at];
    printf("%s %lld %lld %d %d %lld %d %d %lld %lld\n", name, o->id, o->price, o->customer, o->quantity, o->created, o->region, o->open, o->weight, o->note);
}
static int both(List *l) {
    Order o = {1000, 0, 0, 3};
    add(l, o);
    return l->n - orders.n;
}

int main(void) {
    printf("%lld %lld %d\n", worth(&orders), global_worth(0), orders.n);
    fill(&orders, 100, 1);
    fill(&mine, 50, 500);
    long long total = 0;
    for (int r = 0; r < 10; r++) total += worth(&orders) + worth(&mine) * 2 + global_worth(r % 7);
    printf("%lld\n", total);
    change(&orders, 3, 4);
    change(&mine, 0, 2);
    show("orders", &orders, 4);
    show("mine", &mine, 2);
    show("last", &mine, -1);
    int a = both(&mine), b = both(&orders);
    printf("%d %d %d %d\n", a, b, mine.n, orders.n);
    show("added", &orders, -1);
    printf("%lld %lld\n", worth(&mine), worth(&orders));
    orders.n = 0;
    printf("%lld %d %d\n", worth(&orders), orders.n, mine.n);
}
