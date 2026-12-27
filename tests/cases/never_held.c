// What never_held.sf counts, worked out from the lengths its strings have.
#include <stdio.h>
#include <string.h>
static int size(int n) { char s[80]; return sprintf(s, "a text of some length, number %d", n); }
static int early(int n) {
    if (n % 3 == 0) return 1;
    if (n % 3 == 1) return size(n) + (int)strlen(" and more of it");
    int t = 0;
    for (int i = 0; i < n % 5; i++) { t += size(i) + size(n); if (t > 200) return t; }
    return t;
}
// (3 and 0 are in the map)
static int late(int n) {
    int k = n % 7;
    while (k > 0) {
        k--;
        if (k == 2) continue;
        if (k == 1 && n % 2 == 0) return -k;
        if (k == 3) return 33;
        if (k == 0) return 5;
    }
    return k;
}
static int either(int a, int n) {
    if (n < 0) return a;
    if (n == 0) return a + 1;
    int s = n % 2 == 0 ? a + size(n) : a;
    return n % 4 == 0 ? s : s + 1 + a;
}
int main(void) {
    int sum = 0, sizes = 0, seen[40] = {0}, different = 0;
    for (int i = 0; i < 20000; i++) {
        sum = (sum * 31 + early(i) + 7 * late(i)) % 1000003;
        sizes = (sizes + either(size(i % 40), i % 9 - 1)) % 1000003;
        sum += ++seen[i * 7 % 40];
    }
    for (int i = 0; i < 40; i++) different += seen[i] > 0;
    printf("%d %d %d %d x,x a text of some length, number 1.\n", sum, sizes, different, seen[39]);
    return 0;
}
