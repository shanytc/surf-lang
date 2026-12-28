// See random.sf: the same jobs with std::mt19937, started as CPython starts it (`Seed`), and the numbers taken from it as
// CPython takes them.
#ifndef VARIANT
#define VARIANT 0
#endif
#include <cstdint>
#include <cstdio>
#include <numeric>
#include <random>
#include <utility>
#include <vector>

struct Seed {
    using result_type = uint32_t;
    uint32_t key;
    template <class It> void generate(It from, It to) {
        uint32_t s[624];
        s[0] = 19650218u;
        for (int i = 1; i < 624; i++) { s[i] = 1812433253u * (s[i - 1] ^ (s[i - 1] >> 30)) + i; }
        int i = 1;
        for (int k = 624; k; k--) {
            s[i] = (s[i] ^ ((s[i - 1] ^ (s[i - 1] >> 30)) * 1664525u)) + key;
            if (++i >= 624) { s[0] = s[623]; i = 1; }
        }
        for (int k = 623; k; k--) {
            s[i] = (s[i] ^ ((s[i - 1] ^ (s[i - 1] >> 30)) * 1566083941u)) - i;
            if (++i >= 624) { s[0] = s[623]; i = 1; }
        }
        s[0] = 0x80000000u;
        for (int k = 0; k < 624; k++) { *from++ = s[k]; }
    }
};

Seed seed{42};
std::mt19937 g(seed);

inline double random_() {
    uint32_t a = (uint32_t)g() >> 5, b = (uint32_t)g() >> 6;
    return (a * 67108864.0 + b) * (1.0 / 9007199254740992.0);
}
inline uint32_t below(uint32_t n) {
    int bits = 0;
    while (bits < 32 && (n >> bits)) { bits++; }
    uint32_t r = (uint32_t)g() >> (32 - bits);
    while (r >= n) { r = (uint32_t)g() >> (32 - bits); }
    return r;
}
void shuffle(std::vector<int>& v) {
    for (int i = (int)v.size() - 1; i > 0; i--) { std::swap(v[i], v[below(i + 1)]); }
}

int main() {
    if (VARIANT == 0) {
        int inside = 0;
        for (int i = 0; i < 20000000; i++) {
            double x = random_();
            double y = random_();
            if (x * x + y * y < 1.0) { inside++; }
        }
        printf("%d\n", inside);

        int counts[7] = {0};
        for (int i = 0; i < 30000000; i++) { counts[1 + below(6)]++; }
        printf("%d %d %d %d %d %d\n", counts[1], counts[2], counts[3], counts[4], counts[5], counts[6]);

        std::vector<int> v(1000000);
        std::iota(v.begin(), v.end(), 0);
        for (int i = 0; i < 5; i++) { shuffle(v); }
        printf("%d %d %d\n", v[0], v[500000], v[999999]);
    } else {
        std::vector<int> v(10000);
        for (int i = 0; i < 10000; i++) { v[i] = i * 7 % 1000; }
        int64_t sum = 0;
        for (int i = 0; i < 5000000; i++) { sum += v[below(10000)]; }
        printf("%lld\n", (long long)sum);
        int64_t mixed = 0;
        for (int i = 0; i < 16000000; i++) { mixed ^= (int64_t)(uint32_t)g(); }
        printf("%lld\n", (long long)mixed);
        std::vector<int> w(4000000);
        std::iota(w.begin(), w.end(), 0);
        shuffle(w);
        printf("%d %d %d\n", w[0], w[2000000], w[3999999]);
    }
    return 0;
}
