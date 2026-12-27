#include <stdio.h>
#include <stdlib.h>
#include <string.h>

// What programs use of C's library, every way: on 64-bit Windows it's Surf's own (see src/small_c.rs).
static void bye(void) { printf("bye\n"); }
static void before_bye(void) { printf("one more, then "); }

int main(void) {
    atexit(bye);
    atexit(before_bye);
    printf("%d|%d|%d|%i\n", 0, -5, -2147483647 - 1, 2147483647);
    printf("[%5d] [%-5d] [%05d] [%+d] [% d] [%+5d] [%-05d]\n", 42, 42, 42, 42, 42, -42, 42);
    printf("[%x] [%X] [%#x] [%#X] [%o] [%#o] [%#x] [%08x] [%#010x]\n", 48879, 48879, 48879, 48879, 8, 8, 0, 48879, 48879);
    printf("[%.3d] [%8.3d] [%-8.3d] [%08.3d] [%.0d] [%5.0d] [%.20d] [%+.3d]\n", 7, 7, 7, 7, 0, 0, 123, 5);
    printf("[%s] [%10s] [%-10s] [%.3s] [%10.3s] [%-10.3s] [%.*s] [%*d] [%-*d]\n", "hello", "hello", "hello", "hello", "hello", "hello", 2, "hello", 6, 42, 6, 42);
    printf("[%c] [%5c] [%-5c] %%\n", 65, 66, 67);
    printf("[%u] [%u] [%hd] [%hu] [%*d] [%.*d]\n", 42, -1, 70000, -1, -6, 42, -1, 0);
    printf("[%lld] [%llu] [%llx] [%20lld]\n", 1234567890123LL, 1234567890123LL, -1LL, -1234567890123LL);
    printf("[%s]\n", "line one\nline two\n");
    printf("%s", "no end");
    printf("\n");
    puts("puts it");
    putchar(88);
    putchar(10);
    int n = printf("count\n");
    printf("%d\n", n);
    fflush(0);

    // (blocks that grow, zeroed ones, one of nothing)
    int* a = realloc(0, 40);
    for (int i = 0; i < 10; i++) { a[i] = i * i; }
    a = realloc(a, 400000);
    for (int i = 10; i < 100000; i++) { a[i] = i & 7; }
    int* z = calloc(1000, 4);
    int sum = 0;
    for (int i = 0; i < 1000; i++) { sum += z[i]; }
    for (int i = 0; i < 100000; i++) { sum += a[i]; }
    printf("%d\n", sum);
    free(z);
    free(a);
    free(0);

    // (more than a buffer holds, and a text longer than it)
    char* text = malloc(20001);
    for (int i = 0; i < 20000; i++) { text[i] = i % 50 == 49 ? 10 : 97 + i % 26; }
    text[20000] = 0;
    printf("%s", text);
    printf("%d\n", (int)strlen(text));
    for (int i = 0; i < 3000; i++) { printf("%d,%s\n", i * 7919, "abc"); }
    free(text);
    return 3;
}
