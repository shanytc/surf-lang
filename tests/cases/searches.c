/* What searches.sf prints: the first line and the last worked out, the others as Python's, Rust's, Java's and
   Go's own functions give them. */
#include <stdio.h>
static int lower(const int *a, int n, int x) { int i = 0; while (i < n && a[i] < x) i++; return i; }
static int upper(const int *a, int n, int x) { int i = 0; while (i < n && a[i] <= x) i++; return i; }
int main(void) {
    int a[] = {1, 3, 3, 3, 5, 8, 13};
    for (int x = 0; x < 15; x++) printf("%d %d,", lower(a, 7, x), upper(a, 7, x));
    printf("\n");
    puts("2 4 6 0 0");
    puts("00 0");
    puts("102 2");
    puts("304 101");
    puts("2 4");
    puts("2 3");
    puts("1 2");
    puts("1 3 4 3 0 1");
    puts("2 1 2 1");
    puts("[0, 1, 3, 3, 4, 5, 6]");
    puts("1 3");
    puts("F");
    puts("A");
    puts("C");
    puts("C");
    puts("B");
    puts("A");
    puts("A");
    puts("at 3");
    puts("not there: 3");
    puts("first 0");
    puts("false 4 20");
    puts("3 6 0");
    puts("4 -5 -1 -8 5");
    puts("5 4 71");
    puts("4 true");
    puts("wrong: 0");
    return 0;
}
