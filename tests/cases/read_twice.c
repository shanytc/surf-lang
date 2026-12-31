#include <stdio.h>

int main(void) {
    char t[40];
    int values[] = {4, 7, 30, 1000};
    for (int i = 0; i < 4; i++) {
        int v = values[i] > 5 ? values[i] : 5;
        double d = i > 0.5 ? i : 0.5;
        int n = snprintf(t, 40, "%d of %d: %d %s %.2f", i + 1, 4, v, "or more", d);
        printf("%d [%s]\n", n, t);
    }
    int n = snprintf(t, 6, "%lld", 5000000000LL);
    printf("%d [%s]\n", n, t);
    return 0;
}
