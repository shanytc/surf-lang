// C++'s <algorithm> at six jobs: 3 million numbers sorted by a rule of the program's own, the middle one of 8 million, the
// least 100 of 8 million, values left out and repeats dropped, every order of ten, 3 million searches by halves. VARIANT:
// 2 million structs sorted by a field, equal ones kept as they were. Surf compiles this same file (see algorithms.sf).
#ifndef VARIANT
#define VARIANT 0
#endif
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <numeric>
#include <vector>

struct Order { int64_t id; int price; int count; };

uint64_t x = 88172645463325252ull;
uint64_t random_next() {
    x ^= x << 13; x ^= x >> 7; x ^= x << 17;
    return x;
}

std::vector<int> numbers(int n, int below) {
    std::vector<int> v(n);
    for (int i = 0; i < n; i++) { v[i] = (int)((random_next() >> 33) % below); }
    return v;
}

int main() {
    if (VARIANT == 0) {
        std::vector<int> v = numbers(3000000, 1000000000);
        std::sort(v.begin(), v.end(), [](int a, int b) { return a % 1000 != b % 1000 ? a % 1000 < b % 1000 : a < b; });
        printf("%d %d %d\n", v[0], v[1500000], v[2999999]);

        std::vector<int> w = numbers(8000000, 1000000000);
        std::vector<int> m(w.begin(), w.end());
        std::nth_element(m.begin(), m.begin() + 4000000, m.end());
        printf("%d\n", m[4000000]);
        std::partial_sort(w.begin(), w.begin() + 100, w.end());
        printf("%d %d\n", w[0], w[99]);

        std::vector<int> u = numbers(8000000, 20);
        u.erase(std::remove_if(u.begin(), u.end(), [](int a) { return a % 5 == 0; }), u.end());
        u.erase(std::unique(u.begin(), u.end()), u.end());
        std::transform(u.begin(), u.end(), u.begin(), [](int a) { return a * 3 + 1; });
        printf("%d %d %d\n", (int)u.size(), std::accumulate(u.begin(), u.end(), 0), (int)std::count_if(u.begin(), u.end(), [](int a) { return a > 30; }));

        int p[10] = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9};
        int up = 0;
        do { up += p[0] < p[9]; } while (std::next_permutation(p, p + 10));
        printf("%d\n", up);

        std::sort(v.begin(), v.end());
        int64_t places = 0;
        for (int i = 0; i < 3000000; i++) { places += std::lower_bound(v.begin(), v.end(), (int)((random_next() >> 33) % 1000000000)) - v.begin(); }
        printf("%lld\n", (long long)places);
    } else {
        std::vector<Order> orders(2000000);
        for (int i = 0; i < 2000000; i++) {
            orders[i].id = i;
            orders[i].price = (int)((random_next() >> 33) % 100000);
            orders[i].count = i % 7;
        }
        std::stable_sort(orders.begin(), orders.end(), [](const Order& a, const Order& b) { return a.price < b.price; });
        int64_t sum = 0;
        for (int i = 0; i < 2000000; i++) { sum = sum * 31 % 1000000007 + orders[i].id + orders[i].count; }
        printf("%d %lld %lld\n", orders[0].price, (long long)orders[1000000].id, (long long)sum);
    }
    return 0;
}
