// See records.sf.
#include "../common.h"
#if VARIANT
#define N 100000
#define ROUNDS 400
#else
#define N 2000000
#define ROUNDS 20
#endif

typedef struct {
    int64_t id, price;
    int customer, quantity;
    int64_t created, shipped, discount, weight;
    int region, status, warehouse, flags;
} Order;

static int64_t worth(const Order *orders, int n, int status) {
    int64_t total = 0;
    for (int i = 0; i < n; i++)
        if (orders[i].status == status) total += orders[i].price * orders[i].quantity;
    return total;
}

static int64_t pieces(const Order *orders, int n) {
    int64_t count = 0;
    for (int i = 0; i < n; i++) count += orders[i].quantity;
    return count;
}

int main(void) {
    Order *orders = NULL;
    int n = 0, room = 0;
    for (int k = 0; k < N; k++) {
        next();
        if (n == room) {
            room = room ? room * 2 : 4;
            orders = realloc(orders, room * sizeof *orders);
        }
        orders[n++] = (Order){
            .id = k, .price = x % 10000, .customer = (x >> 20) & 65535, .quantity = (x >> 40) & 15,
            .created = (int64_t)k * 7, .shipped = (int64_t)k * 9, .discount = 5, .weight = 15, .region = (x >> 50) & 7,
            .status = (x >> 55) & 3, .warehouse = k & 63, .flags = 0,
        };
    }
    int64_t total = 0, sum = 0;
    for (int round = 0; round < ROUNDS; round++) total += worth(orders, n, round & 3) + pieces(orders, n);
    for (int round = 0; round < 200000; round++) {
        next();
        const Order *o = &orders[x % N];
        sum += o->id + o->price + o->customer + o->quantity + o->created + o->shipped + o->discount + o->weight + o->region + o->status + o->warehouse + o->flags;
    }
    printf("%lld %lld\n", (long long)total, (long long)sum);
    free(orders);
}
