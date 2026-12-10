/* Halving runs done at once (see halving_runs.sf) */
#include <stdio.h>

int collatz(int n) {
    int steps = 1;
    while (n != 1) {
        if (n % 2 == 0) n = n / 2;
        else n = 3 * n + 1;
        steps++;
    }
    return steps;
}

int collatz_and(int n) {
    int steps = 0;
    while (1 != n) {
        steps++;
        if ((n & 1) == 0) n = n >> 1;
        else n = n * 3 + 1;
    }
    return steps;
}

int collatz_odd_first(int n) {
    int steps = 0, rounds = 7;
    while (n != 1) {
        if (n % 2 != 0) n = 1 + 3 * n;
        else n = n / 2;
        steps++;
        rounds++;
    }
    return steps * 1000 + rounds;
}

int collatz_and_one(int n) {
    int steps = 0;
    while (n != 1) {
        if ((n & 1) == 1) n = 3 * n + 1;
        else n = n >> 1;
        steps++;
    }
    return steps;
}

// (no counter: what it ends at)
int ends(int n) {
    while (n != 1) {
        if (n % 2 == 0) n = n / 2;
        else n = 3 * n + 1;
    }
    return n;
}

// (3n - 1, to 5)
int minus(int n) {
    int steps = 0;
    while (n != 5) {
        if (n % 2 == 0) n = n / 2;
        else n = 3 * n - 1;
        steps++;
    }
    return steps;
}

// (5n + 1, and to 3)
int five(int n) {
    int steps = 0;
    while (n != 1) {
        if (n % 2 == 0) n = n / 2;
        else n = 5 * n + 1;
        steps++;
    }
    return steps;
}

int to_three(int n) {
    int steps = 0;
    while (n != 3) {
        if (n % 2 == 0) n = n / 2;
        else n = 3 * n + 1;
        steps++;
    }
    return steps;
}

// (not the form: `% 2 == 1` isn't odd for a negative number; an even step that isn't a halving)
int not_odd(int n) {
    int steps = 0;
    while (n != 1) {
        if (n % 2 == 1) n = 3 * n + 1;
        else n = n / 2;
        steps++;
    }
    return steps;
}

int quarter(int n) {
    int steps = 0;
    while (n != 1) {
        if (n % 2 == 0) n = n / 4 * 2 + 1;
        else n = n / 2;
        steps++;
    }
    return steps;
}

int main(void) {
    int sum = 0, best = 0, longest = 0;
    for (int start = 1; start < 20000; start++) {
        int s = collatz(start);
        sum = sum * 31 + s;
        if (s > longest) {
            longest = s;
            best = start;
        }
    }
    printf("%d %d %d\n", sum, best, longest);
    int w = (int)0xAAAAAAAB;
    printf("%d %d %d %d %d\n", collatz(w), collatz_and(w), collatz_odd_first(w), collatz_and_one(w), ends(w));
    int starts[12] = {1, 2, 3, 6, 7, 27, 97, 871, 1024, 65536, 77031, 1073741824};
    for (int i = 0; i < 12; i++) {
        int n = starts[i];
        printf("%d: %d %d %d %d %d\n", n, collatz(n), collatz_and(n), collatz_odd_first(n), collatz_and_one(n), ends(n));
    }
    printf("%d %d %d %d\n", minus(7), minus(80), minus(5), minus(10));
    printf("%d %d %d %d\n", five(3), five(6), five(1024), five(1));
    printf("%d %d %d\n", to_three(3), to_three(6), to_three(3 * 4096));
    printf("%d %d %d\n", not_odd(27), not_odd(1024), quarter(9));
    return 0;
}
