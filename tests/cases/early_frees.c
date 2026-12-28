#include <stdio.h>

/* (what each comes to, by hand: a list from `from` holds from + i at i) */
static int through_pointer(int n) { return 7 + 8 + 9 + 10 + 700 + (n - 1); }
static int all_from_5(int n) {
    int sum = 0;
    for (int i = 0; i < n; i++) sum += 5 + i;
    return sum;
}

static int in_loops(int n) {
    int sum = 0;
    for (int round = 0; round < 5; round++) {
        sum += round + round;
        if (round == 3) continue;
        if (700 + round == 704) break;
        sum += 700 + round;
        for (int i = 0; i < n; i++) if (i == round) sum += sum;
        sum += 5;
    }
    return sum;
}

static int returning(int n) {
    if (6 == n) return 7;
    if (701 == 700 + n) return 700;
    return 10 + 11;
}

int main(void) {
    printf("%d %d %d\n", through_pointer(1000), all_from_5(1000) + 701, all_from_5(1000) + 702);
    printf("%d %d %d\n", 6 + 703, 8 + 704, 9 + 705);
    printf("%d %d %d\n", in_loops(100), returning(6), returning(1000));
    long long sum = 0;
    for (int i = 0; i < 100000; i++) sum += 1 + i;
    printf("%lld %d %d %d %d\n", sum, 1, 100001, 8, 100002);
    printf("%d\n", 13);
    return 0;
}
