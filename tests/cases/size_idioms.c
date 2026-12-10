/* Ways the shorter code says the same thing (see size_idioms.sf) */
#include <stdio.h>


int at = 0;
int data[12] = {7, 3, 9, 1, 8, 2, 6, 5, 4, 10, 0, -1};

int next(void) {
    int v = data[at];
    at++;
    return v;
}

int length_of(const char *text, int from) {
    int n = from;
    while (text[n] != 0) n++;
    return n;
}

int count_of(const char *text) {
    return length_of(text, 0);
}

int least(int *a, int i, int j) {
    return a[i] < a[j] ? a[i] : a[j];
}

int most(int *a, int i, int j) {
    return a[i] > a[j] ? a[i] : a[j];
}

int main(void) {
    printf("\n");
    printf("x");
    printf("Done.\n");
    printf("100%% sure\n");
    printf("back\\n");
    printf("\n");
    int n = printf("counted\n");
    printf("%d\n", n);
    printf("%d %d %d %d\n", count_of("the"), count_of(""), length_of("hello", 2), count_of("ab\0cd"));
    int s = 0;
    for (int i = 0; i < 11; i++) s = s * 10 + least(data, i, i + 1) + most(data, i, 10 - i);
    printf("%d\n", s);
    int total = 0;
    int c = next();
    while (c > 0) {
        total = total * 3 + c;
        c = next();
    }
    printf("%d %d\n", total, at);
    return 0;
}
