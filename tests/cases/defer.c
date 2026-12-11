#include <stdio.h>
#include <string.h>

static int early(int n) {
    if (n > 5) {
        int r = n * 2;
        printf("early: a block\n");
        printf("early: the first defer runs last\n");
        return r;
    }
    printf("early: only when n <= 5\n");
    printf("early: a block\n");
    printf("early: the first defer runs last\n");
    return n;
}

static void values(void) {
    int x = 1;
    int then = x;
    x = 2;
    printf("the value at the end: %d\n", x);
    printf("the value it had then: %d\n", then);
}

static void rounds(void) {
    for (int i = 0; i < 4; i++) {
        if (i == 1) {
            printf("round %d ends\n", i);
            continue;
        }
        if (i == 3) {
            printf("round %d ends\n", i);
            break;
        }
        printf("round %d\n", i);
        printf("round %d ends\n", i);
    }
}

int main(void) {
    printf("%d\n", early(9));
    printf("%d\n", early(2));
    values();
    rounds();
    printf("made 3 (deferred)\n");
    printf("made 3!\n");
    int sums[4] = {0};
    for (int k = 0; k < 4; k++) sums[k] = k * 10;
    printf("[%d, %d, %d, %d]\n", sums[0], sums[1], sums[2], sums[3]);
    return 0;
}
