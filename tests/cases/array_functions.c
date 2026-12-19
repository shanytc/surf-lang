/* Arrays' functions (array_functions.sf), done by hand in C: searching, changing in place,
 * parts and lists of the values, printed as Surf prints them. */
#include <stdio.h>
#include <string.h>

typedef struct { int x, y; } Point;

static void ints(const int *a, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf(i ? ", %d" : "%d", a[i]);
    printf("]");
}

static int index_of(const int *a, int n, int x) {
    for (int i = 0; i < n; i++) if (a[i] == x) return i;
    return -1;
}

static int count_of(const int *a, int n, int x) {
    int found = 0;
    for (int i = 0; i < n; i++) found += a[i] == x;
    return found;
}

static void sort_ints(int *a, int n) {
    for (int i = 1; i < n; i++)
        for (int j = i; j > 0 && a[j] < a[j - 1]; j--) { int t = a[j]; a[j] = a[j - 1]; a[j - 1] = t; }
}

static void rotate_left(int *a, int n, int k) {
    int spare[16];
    memcpy(spare, a, k * sizeof(int));
    memmove(a, a + k, (n - k) * sizeof(int));
    memcpy(a + n - k, spare, k * sizeof(int));
}

static const char *b(int v) { return v ? "true" : "false"; }

static int has(const int *values, int wanted) { return index_of(values, 4, wanted) >= 0; }

int main(void) {
    int a[6] = {4, 8, 15, 16, 23, 42};
    printf("%s %s %s %s %s\n", b(index_of(a, 6, 15) >= 0), b(index_of(a, 6, 7) >= 0), b(index_of(a, 6, 7) < 0), b(index_of(a, 6, 16) >= 0), b(index_of(a, 6, 99) >= 0));
    printf("%d %d %d Some(%d) Some(%d)\n", index_of(a, 6, 23), index_of(a, 6, 4), index_of(a, 6, 5), a[0], a[5]);

    int v7[7] = {3, 1, 4, 1, 5, 9, 2};
    printf("%d %d\n", count_of(v7, 7, 1), count_of(v7, 7, 7));
    for (int i = 0, j = 6; i < j; i++, j--) { int t = v7[i]; v7[i] = v7[j]; v7[j] = t; }
    ints(v7, 7); printf("\n");
    sort_ints(v7, 7);
    ints(v7, 7); printf("\n");
    { int t = v7[0]; v7[0] = v7[6]; v7[6] = t; }
    ints(v7, 7); printf("\n");
    rotate_left(v7, 7, 2);
    ints(v7, 7); printf("\n");
    rotate_left(v7, 7, 7 - 3);
    ints(v7, 7); printf("\n");
    memset(v7, 0, sizeof v7);
    ints(v7, 7); printf("\n");

    int c[5] = {10, 20, 30, 40, 50};
    ints(c + 1, 2); printf(" "); ints(c + 1, 3); printf(" "); ints(c + 3, 2); printf(" "); ints(c, 2); printf(" "); ints(c + 2, 2); printf(" "); ints(c + 3, 2); printf("\n");
    int v[6], l[6], joined[7];
    memcpy(v, c, sizeof c); v[5] = 60;
    memcpy(l, c, sizeof c); l[5] = 70;
    memcpy(joined, c, sizeof c); joined[5] = 1; joined[6] = 2;
    ints(v, 6); printf(" "); ints(l, 6); printf(" "); ints(c, 5); printf(" "); ints(joined, 7); printf("\n");
    int total = 0, over = 0, doubled[5], any = 0, all = 1;
    for (int i = 0; i < 5; i++) {
        total += c[i] / 10;
        over += c[i] > 25;
        doubled[i] = c[i] * 2;
        any |= c[i] > 45;
        all &= c[i] > 5;
    }
    printf("%d %d ", total, over); ints(doubled, 5); printf(" %s %s\n", b(any), b(all));
    printf("Some(%d) [", index_of(c, 5, 40));
    for (int i = 0; i + 4 <= 5; i++) { if (i) printf(", "); ints(c + i, 4); }
    printf("] [");
    for (int i = 0; i < 5; i += 2) { if (i) printf(", "); ints(c + i, 5 - i < 2 ? 5 - i : 2); }
    printf("]\n");
    int backwards = 0, again = 0;
    for (int i = 4; i >= 0; i--) backwards = backwards * 10 + c[i] / 10;
    for (int i = 4; i >= 0; i--) again = again * 10 + c[i] / 10;
    printf("%d %d\n", backwards, again);

    const char *names[4] = {"cy", "al", "bo", "di"};
    printf("true 3 cy-al-bo-di\n");
    for (int i = 1; i < 4; i++)
        for (int j = i; j > 0 && strcmp(names[j], names[j - 1]) < 0; j--) { const char *t = names[j]; names[j] = names[j - 1]; names[j - 1] = t; }
    printf("[\"%s\", \"%s\", \"%s\", \"%s\"]\n", names[0], names[1], names[2], names[3]);
    /* by key: "bo" first (key 0), the rest keep their order (key 1) */
    const char *keyed[4];
    int k = 0;
    for (int i = 0; i < 4; i++) if (strcmp(names[i], "bo") == 0) keyed[k++] = names[i];
    for (int i = 0; i < 4; i++) if (strcmp(names[i], "bo") != 0) keyed[k++] = names[i];
    printf("[\"%s\", \"%s\", \"%s\", \"%s\"]\n", keyed[0], keyed[1], keyed[2], keyed[3]);
    printf("[-1.0, 0.0, 2.5, 7.25] true 3\n");

    Point points[3] = {{3, 1}, {1, 2}, {2, 0}};
    int found = 0, same = 0;
    for (int i = 0; i < 3; i++) {
        found |= points[i].x == 1 && points[i].y == 2;
        same += points[i].x == 2 && points[i].y == 0;
    }
    printf("%s %d\n", b(found), same);
    for (int i = 1; i < 3; i++)
        for (int j = i; j > 0 && points[j].x < points[j - 1].x; j--) { Point t = points[j]; points[j] = points[j - 1]; points[j - 1] = t; }
    printf("%d%d%d [%d, %d, %d]\n", points[0].x, points[1].x, points[2].x, points[0].y, points[1].y, points[2].y);

    int bag[5] = {5, 3, 9, 1, 7};
    sort_ints(bag, 5);
    int small[4] = {1, 2, 3, 4};
    ints(bag, 5); printf(" %s %s %s\n", b(index_of(bag, 5, 9) >= 0), b(has(small, 3)), b(has(small, 8)));

    int d[4] = {7, 3, 5, 1};
    sort_ints(d, 4);
    printf("%d %d %d\n", d[0], index_of(d, 4, 5), count_of(d, 4, 7));
    return 0;
}
