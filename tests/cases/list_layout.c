#include <stdio.h>
#include <string.h>
typedef struct { long long id; double price; int customer, quantity; long long created; unsigned char region, open; double weight; long long note; } Order;
static Order orders[1000];
static int calls = 0;
static int next(int k) { calls = calls * 3 % 1000003 + k; return calls; }

static void sums(int n) {
    for (int k = 0; k < n; k++) {
        Order *o = &orders[k];
        memset(o, 0, sizeof *o);
        o->note = next(1);
        o->price = next(2) % 100 * 0.25;
        o->id = k;
        o->customer = next(3) % 50;
        o->quantity = k % 7;
        o->created = next(4);
        o->region = k % 5;
        o->open = k % 3 == 0;
    }
    double total = 0;
    int many = 0;
    for (int r = 0; r < 4; r++) {
        for (int i = 0; i < n; i++) if (orders[i].open) total += orders[i].price * orders[i].quantity;
        for (int i = 0; i < n; i++) many += orders[i].quantity;
        for (int i = 1; i < n; i++) {
            if (orders[i].quantity == orders[i - 1].quantity) many += 100;
            if (i > 90) break;
        }
    }
    printf("%d %d %d %d\n", n, (int)(total * 100), many, calls);
    long long check = 0;
    for (int i = 0; i < n; i++) { Order *o = &orders[i]; check = (check * 31 + o->id + o->customer + o->created + o->region + o->note + o->quantity) % 1000000007; }
    if (n > 3) {
        orders[2].quantity += 5;
        orders[n - 1].note = 77;
        orders[1].price = orders[2].price + (double)orders[n - 1].note;
        orders[0].region = 250;
        orders[0].region += 10;
        Order some = orders[1];
        some.price += 1;
        printf("%d %lld %d %d %d %d %d\n", orders[2].quantity, orders[n - 1].note, (int)(orders[1].price * 100), (int)(some.price * 100), orders[0].region, (int)(orders[3].weight * 100), orders[3].open);
    }
    printf("%lld %d\n0\n", check, n);
    for (int r = 0; r < 2; r++) total += 2.5;
    printf("1 9 0 %d\n", (int)(total * 100));
}

int main(void) {
    int sizes[] = {0, 1, 3, 4, 50, 1000};
    for (int i = 0; i < 6; i++) sums(sizes[i]);
    double total = 0, price[20];
    for (int k = 0; k < 20; k++) price[k] = k * 0.5;
    for (int r = 0; r < 3; r++) for (int i = 0; i < 20; i++) total += price[i] + price[i] * i;
    price[1] = 1000;
    for (int r = 0; r < 3; r++) for (int i = 0; i < 20; i++) total += price[i];
    printf("%d 20\n", (int)(total * 100));
}
