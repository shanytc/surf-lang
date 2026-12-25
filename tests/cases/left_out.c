#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    printf("0 0 0\n");
    printf("3 5 true\n");
    printf("1 1 0 2 1\n");
    char *text = malloc(6);
    memcpy(text, "hello", 6);
    char *l = strchr(text, 'l');
    printf("%d %d\n", (int)(l - text), l[2]);
    FILE *file = fopen("no/such/file/there", "rb");
    printf("%s %s\n", file == NULL ? "true" : "false", getenv("SURF_NO_SUCH_NAME") == NULL ? "true" : "false");
    printf("one, two, three, four ab3cd\n");
    return 0;
}
