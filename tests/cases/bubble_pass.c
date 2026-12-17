#include <stdio.h>
#include <limits.h>

int moves = 0;
int numbers[40];
int seed = 7;

static int next(void) {
    seed = (seed * 75 + 74) % 65537;
    return seed % 1000 - 500;
}

static void fill(int *a, int n) {
    for (int i = 0; i < n; i++) a[i] = next();
}

static int weighed(int *a, int n) {
    int sum = 0;
    for (int i = 0; i < n; i++) sum += (i + 1) * a[i];
    return sum;
}

static void swap(int *a, int i, int j) {
    int t = a[i];
    a[i] = a[j];
    a[j] = t;
    moves += 1;
}

static void bubble(int *a, int n) {
    for (int end = n - 1; end > 0; end--) {
        int swapped = 0;
        for (int i = 0; i < end; i++) {
            if (a[i] > a[i + 1]) {
                swap(a, i, i + 1);
                swapped = 1;
            }
        }
        if (!swapped) break;
    }
}

static int down(int *a, int n) {
    int count = 0;
    int rounds = 0;
    for (int end = n - 1; end > 0; end--) {
        int last = 0;
        for (int i = 0; i < end; i++) {
            if (a[i] < a[i + 1]) {
                int t = a[i + 1];
                a[i + 1] = a[i];
                a[i] = t;
                count += 2;
                last = 5;
            }
        }
        rounds += 1;
        if (last == 0) break;
    }
    return count * 1000 + rounds;
}

static int pass_from(int *a, int start, int stop) {
    int i = start;
    int swaps = 0;
    while (i < stop) {
        if (a[i + 1] < a[i]) {
            int t = a[i];
            a[i] = a[i + 1];
            a[i + 1] = t;
            swaps += 1;
        }
        i += 1;
    }
    return i * 100 + swaps;
}

static int spread(int *a, int n) {
    int copies = 0;
    for (int i = 0; i < n - 1; i++) {
        if (a[i] > a[i + 1]) {
            a[i] = a[i + 1];
            copies += 1;
        }
    }
    return copies;
}

int main(void) {
    fill(&numbers[0], 40);
    bubble(&numbers[0], 40);
    printf("bubble %d %d %d %d\n", weighed(&numbers[0], 40), moves, numbers[0], numbers[39]);

    fill(&numbers[0], 40);
    int d = down(&numbers[0], 40);
    printf("down %d %d %d %d\n", d, weighed(&numbers[0], 40), numbers[0], numbers[39]);

    fill(&numbers[0], 40);
    moves = 0;
    bubble(&numbers[10], 20);
    printf("middle %d %d\n", weighed(&numbers[0], 40), moves);
    bubble(&numbers[10], 20);
    printf("again %d\n", moves);

    int odd[9] = {5, 0, 5, -1, INT_MAX, 0, INT_MIN, 5, -1};
    moves = 0;
    bubble(&odd[0], 9);
    printf("odd %d\n", moves);
    for (int k = 0; k < 9; k++) printf("%d\n", odd[k]);

    fill(&numbers[0], 40);
    int p = pass_from(&numbers[0], 0, 39);
    printf("pass %d %d\n", p, weighed(&numbers[0], 40));
    p = pass_from(&numbers[0], 12, 20);
    printf("pass %d %d\n", p, weighed(&numbers[0], 40));
    int p1 = pass_from(&numbers[0], 5, 5);
    int p2 = pass_from(&numbers[0], 9, 3);
    printf("pass %d %d\n", p1, p2);
    p = pass_from(&numbers[0], 38, 39);
    printf("one %d %d %d\n", p, numbers[38], numbers[39]);

    fill(&numbers[0], 40);
    int s = spread(&numbers[0], 40);
    printf("spread %d %d\n", s, weighed(&numbers[0], 40));
    return 0;
}
