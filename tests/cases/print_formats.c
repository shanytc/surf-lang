#include <stdio.h>

int main(void) {
    int n = 42;
    const char *s = "text";
    printf("plain\n");
    printf("%d\n", n);
    printf("%d and %d\n", n, n + 1);
    printf("%d-%d\n", 1, 2);
    printf("value: %d\n", n); /* plain text + extra args: specs are appended */
    printf("%s\n", s);
    printf("100%% done\n");
    printf("say \"hi\"\n");
    printf("%s|%s\n", "a", "b");
    return 0;
}
