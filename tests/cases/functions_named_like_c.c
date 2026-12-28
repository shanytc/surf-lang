#include <stdio.h>
#include <string.h>

// (each of the program's functions gives a * 2 + its number)
int main(void) {
    for (int i = 0; i < 20; i++) printf("%d", 2 + i);
    printf("\n");
    for (int i = 20; i < 38; i++) printf("%d", 2 + i);
    printf("\n");
    int v[200], sum = 0;
    for (int k = 0; k < 200; k++) { v[k] = k * 2 - k; sum += v[k]; }
    char s[200] = "a text of some length";
    for (int k = 0; k < 30; k++) sprintf(s + strlen(s), "%d", k);
    printf("200%d%d%d%d%d%.1f%.16f\n", v[7], sum, (int)strlen(s), 30, 29, 2.5, 1.0 / 3.0);
    printf("onetrue3 words\n");
    printf("%d%d\n", 10 + 5, 10 - 1);
    printf("%d%d%d%d\n", 5 * 2, 5 * 2 + 1, 4 * 2, (4 * 2 + 1) * 2);
    printf("true\n");
    printf("%d\n", 3 + 1);
    return 0;
}
