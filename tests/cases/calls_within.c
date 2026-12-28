// The same, each call's result in a variable of its own where the order matters.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct Node { struct Node *left, *right; int value; } Node;
static int made, steps;
static Node *make(int depth, int value) {
    made++;
    Node *n = malloc(sizeof *n);
    *n = (Node){0, 0, value};
    if (depth) { n->left = make(depth - 1, value * 2); n->right = make(depth - 1, value * 2 + 1); }
    return n;
}
static int count(Node *n) { return n->left ? 1 + count(n->left) + count(n->right) : 1; }
static int64_t total(Node *n) { return n ? total(n->left) + total(n->right) * 3 - n->value : 0; }
static int deepest(Node *n) {
    if (!n) return 0;
    int l = deepest(n->left), r = deepest(n->right);
    return (l > r ? l : r) + 1;
}
static void free_tree(Node *n) {
    if (n->left) { free_tree(n->left); free_tree(n->right); }
    steps += n->value % 3;
    free(n);
}
static int counted(int n) {
    steps++;
    if (n <= 0) return steps;
    int before = steps * 2;
    before += counted(n - 1);
    return before - steps;
}
static int power(int x, int n) { return n == 0 ? 1 : n % 2 == 1 ? x * power(x, n - 1) : power(x * x, n / 2); }
static int times(int n) { return n < 2 ? 1 : (int)((unsigned)times(n - 1) * (unsigned)times(n - 2) + n); }
static void hanoi(int n, int a, int b, int c) {
    if (!n) return;
    hanoi(n - 1, a, c, b);
    steps = (steps * 31 + a * 7 + c) % 1000003;
    hanoi(n - 1, b, a, c);
    steps++;
}
static int ways(int left, int most) {
    if (!left) return 1;
    int found = 0;
    for (int i = 1; i <= most; i++) {
        if (i > left) return found;
        found += ways(left - i, i);
    }
    return found;
}
static double halves(double x, int n) { return n == 0 ? x : halves(x / 2.0, n - 1) - halves(x / 3.0, n - 1) * 0.5; }
static int taken(int n) { return n < 1 ? 7 : taken(taken(n - 1) - 8 + n % 2 - n) + n; }
static bool first(int n, int m) { return n > 20 || (m > 5 && first(n + 3, m - 1)) || (n % 7 == 3 && first(n + 1, m)); }
static int ack(int m, int n) { return m == 0 ? n + 1 : n == 0 ? ack(m - 1, 1) : ack(m - 1, ack(m, n - 1)); }
int main(void) {
    Node *t = make(9, 1);
    printf("%d %d %lld %d\n", made, count(t), (long long)total(t), deepest(t));
    free_tree(t);
    printf("%d\n", steps);
    int c = counted(9);
    printf("%d %d\n", c, steps);
    printf("%d %d\n", power(3, 13), times(9));
    hanoi(9, 1, 2, 3);
    printf("%d\n", steps);
    printf("%d %d\n", ways(24, 24), ways(7, 3));
    printf("%.16g\n", halves(100.0, 9));
    printf("%d\n", taken(12));
    for (int i = 0; i < 6; i++) puts(first(i * 3, i + 5) ? "true" : "false");
    printf("%d %d\n", ack(2, 9), ack(3, 5));
    return 0;
}
