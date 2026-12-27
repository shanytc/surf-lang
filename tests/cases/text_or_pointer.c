#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static char *block(const char *text) {
    char *p = malloc(96);
    memset(p, 35, 96);
    strcpy(p + 32, text);
    return p + 32;
}
static int untouched(const char *p) {
    int n = 0;
    for (int i = 1; i <= 32; i++) if (p[-i] == 35) n++;
    return n;
}
static int name_of(const char *why, int k) {
    const char *said = why == 0 ? "nothing where a value is needed" : why;
    const char *other = k > 1 ? why : "a text that is longer than seven";
    const char *third = k == 0 ? "no" : k == 1 ? "one that is longer" : why;
    printf("%s|%s|%s\n", said, other, third);
    return (said == why ? 1 : 0) + (other == why ? 2 : 0) + (third == why ? 4 : 0);
}

int main(void) {
    char *p = block("0123456789abcdefghijklmnopqrstuvwxyz"), *odd = block("odd") + 1;
    for (int k = 0; k < 3; k++) {
        int a = name_of(p, k), b = name_of(odd, k), c = name_of(0, k == 2 ? 1 : k);
        printf("%d %d %d\n", a, b, c);
    }
    printf("%d %d\n", untouched(p), untouched(odd - 1));
    p[0] = 'X';
    printf("%c %s\n", p[0], p);
    char kept[100];
    strcpy(kept, p);
    p[0] = 'Y';
    printf("%s %d\n", kept, (int)strlen(kept));
    printf("written in the code, and long\n%s\n%s\n", p, p);
    for (int i = 0; i < 5; i++) printf("%s\n", i % 2 == 0 ? p : "or this one, which is long");
    printf("%d\n", untouched(p));
    return 0;
}
