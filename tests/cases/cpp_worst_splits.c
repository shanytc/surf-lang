// std::nth_element and std::partial_sort against a rule that settles which value is less only as it's asked, so that each
// split is as bad as it can be (McIlroy's "killer adversary"): the right values in place, and not too many questions.
// (Here: all of them put in order by a heap.)
#include <stdbool.h>
#include <stdio.h>

int val[20000];
int gas;
int solid;
int cand;
long long asked;

bool less_of(int x, int y) {
    asked += 1;
    if (val[x] == gas && val[y] == gas) {
        if (x == cand) { val[x] = solid; } else { val[y] = solid; }
        solid += 1;
    }
    if (val[x] == gas) { cand = x; } else if (val[y] == gas) { cand = y; }
    return val[x] < val[y];
}

static int v[20000];

static void down(int i, int end) {
    while (2 * i + 1 < end) {
        int j = 2 * i + 1;
        if (j + 1 < end && less_of(v[j], v[j + 1])) { j++; }
        if (!less_of(v[i], v[j])) { return; }
        int t = v[i];
        v[i] = v[j];
        v[j] = t;
        i = j;
    }
}

int main(void) {
    int sizes[4] = {20, 100, 1000, 20000};
    for (int t = 0; t < 4; t++) {
        int n = sizes[t];
        for (int part = 0; part < 5; part++) {
            gas = n + 1;
            solid = 0;
            cand = 0;
            asked = 0;
            for (int i = 0; i < n; i++) { val[i] = gas; }
            for (int i = 0; i < n; i++) { v[i] = i; }
            int k = part == 0 ? n / 2 : part == 1 ? n - 1 : part == 2 ? 0 : part == 3 ? n / 20 : n / 3;
            for (int i = n / 2 - 1; i >= 0; i--) { down(i, n); }
            for (int end = n - 1; end > 0; end--) {
                int x = v[0];
                v[0] = v[end];
                v[end] = x;
                down(0, end);
            }
            int wrong = 0;
            for (int i = 0; i < k; i++) {
                if (val[v[i]] > val[v[k]]) { wrong++; }
                if (part >= 3 && val[v[i]] > val[v[i + 1]]) { wrong++; }
            }
            for (int i = k + 1; i < n; i++) { if (val[v[i]] < val[v[k]]) { wrong++; } }
            printf("%d %d %d: %d wrong, asked %s\n", part, n, k, wrong, asked < 400LL * n ? "not too often" : "too often");
        }
    }
    return 0;
}
