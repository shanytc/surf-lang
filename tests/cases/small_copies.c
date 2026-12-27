#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(void) {
    int a[20], b[20];
    for (int i = 0; i < 20; i++) { a[i] = i * 3 + 1; b[i] = 0; }
    int *p = a, *q = b;
    memcpy(q, p, 8); printf("%d %d %d\n", b[0], b[1], b[2]);
    memcpy(q + 2, p + 2, 12); printf("%d %d %d %d\n", b[2], b[3], b[4], b[5]);
    memcpy(&b[5], &a[5], 12); printf("%d %d %d\n", b[5], b[7], b[8]);
    memcpy(q, p + 1, 40); for (int i = 0; i < 12; i++) printf("%d \n", b[i]); printf("\n");
    memset(q, 0, 4); memset(q + 1, 0, 24); for (int i = 0; i < 12; i++) printf("%d \n", b[i]); printf("\n");
    memset(q, 255, 8); printf("%d %d %d\n", b[0], b[1], b[2]);
    memcpy(q, p, 13); memcpy(q + 9, p, 44); for (int i = 0; i < 20; i++) printf("%d \n", b[i]); printf("\n");
    unsigned char *s = malloc(16); memcpy(s, p, 1); printf("%d\n", s[0]);
    return 0;
}
