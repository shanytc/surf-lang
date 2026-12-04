#include <stdio.h>

double vals[6];
int back[3] = {-2, -1, -3};
int calls = 0;

static int offset(int i) {
    calls += 1;
    return back[i];
}

static int at(double *p, int n) {
    double x = *(p + n);
    return (int)(x * 2.0);
}

static int reach(double *p, int i) {
    double x = *(p + offset(i));
    return (int)(x * 4.0);
}

static void fill(void) {
    for (int i = 0; i < 6; i++) vals[i] = 1.5 + i;
}

int main(void) {
    fill();
    double *p = &vals[4];
    int sum = 0;
    for (int i = 0; i < 3; i++) sum = sum * 100 + at(p, back[i]) + reach(p, i);
    printf("%d %d\n", sum, calls);
    return 0;
}
