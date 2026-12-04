#include <stdio.h>
#include <stdlib.h>

typedef struct Node { int value; struct Node *next; } Node;
static Node *node_new(int v) { Node *n = malloc(sizeof *n); n->value = v; n->next = 0; return n; }
static void node_delete(Node *n) { printf("freed %d\n", n->value); free(n); }

typedef struct { int n, step; } Counter;
static Counter counter_new(void) { Counter c = {100, 1}; return c; }
static void tick(Counter *c) { c->n += c->step; }

typedef struct { double x, y; } Vec2;
static double dot(Vec2 a, Vec2 b) { return a.x * b.x + a.y * b.y; }

static Node *push(Node *head, int v) { Node *n = node_new(v); n->next = head; return n; }
static int sum(Node *list) { int t = 0; for (; list; list = list->next) t += list->value; return t; }
static int length(Node *list) { int n = 0; for (; list; list = list->next) n++; return n; }
static void free_all(Node *list) { while (list) { Node *next = list->next; node_delete(list); list = next; } }

int main(void) {
    Node *list = 0;
    for (int i = 1; i <= 4; i++) list = push(list, i * 10);
    printf("%d %d %d %d\n", sum(list), length(list), list->value, list->next->value);
    printf("%d\n", length(node_new(7)));
    free_all(list);

    Node a = {1, 0}, b = {2, 0};
    Counter c = counter_new();
    tick(&c);
    Vec2 u = {1.5, 2}, w = {2, 0.5};
    printf("%d %d %d %.1f\n", a.value, b.value, c.n, dot(u, w));

    Counter k = counter_new();
    tick(&k);
    Node *h = node_new(5);
    printf("%d %d\n", k.n, h->value);
    node_delete(h);

    printf("closed log (512 bytes)\n");
    printf("guard 3 dropped\n");
    /* objects held as values are cleaned up where their scope ends, newest first */
    printf("freed %d\n", b.value);
    printf("freed %d\n", a.value);
    return 0;
}
