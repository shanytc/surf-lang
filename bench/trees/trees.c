// See trees.sf.
#include "../common.h"
#define DEPTH (VARIANT ? 20 : 10)
#define TREES (VARIANT ? 12 : 12000)
typedef struct Node { struct Node *left, *right; } Node;

static Node *make(int depth) {
    Node *n = malloc(sizeof(Node));
    n->left = depth ? make(depth - 1) : NULL;
    n->right = depth ? make(depth - 1) : NULL;
    return n;
}
static int count(const Node *n) { return n->left ? 1 + count(n->left) + count(n->right) : 1; }
static void drop(Node *n) {
    if (n->left) {
        drop(n->left);
        drop(n->right);
    }
    free(n);
}

int main(void) {
    Node *kept = make(16);
    uint64_t total = 0;
    for (int i = 0; i < TREES; i++) {
        Node *t = make(DEPTH);
        total += (uint64_t)count(t);
        drop(t);
    }
    printf("%llu %d\n", (unsigned long long)total, count(kept));
    drop(kept);
}
