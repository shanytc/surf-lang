/* C's printf (see printf_every_form.sf) */
#include <stdio.h>
#include <stdlib.h>

static void lines(int n) {
    /* a text longer than the buffer what's printed is kept in, with line ends in it */
    unsigned char *text = (unsigned char *)malloc(n + 1);
    for (int i = 0; i < n; i++) text[i] = (unsigned char)(i % 71 == 70 ? 10 : 97 + i % 26);
    text[n] = 0;
    int whole = printf("%-10s|%5d|\n", text, n);
    int cut = printf("[%.*s]\n", n - 5, text);
    printf("%d %d\n", whole, cut);
    free(text);
}

int main(void) {
    int x = -300;
    long long big = -1234567890123LL;
    unsigned u = 4000000000u;
    printf("%5d|%-5d|%05d|%+d|% d\n", -5, -5, -5, 5, 5);
    printf("%lld %llu %llx %d\n", big, big, big, x);
    printf("%x %X %#x %o %#o %u %i\n", 255, 255, 255, 15, 15, u, x);
    printf("%hd %hu %ld\n", x, x, (long)x);
    printf("%c|%3c|%-3c|\n", 'a', 'b', 'c');
    printf("%.2s|%5.2s|%-5s|%5s|%*s|%.*s|\n", "abcdef", "abcdef", "abc", "abc", 6, "abc", 2, "abcdef");
    printf("%.5d|%7.5d|%u%%|100%%\n", 42, 42, 42u);
    printf("%s and then %4d of %s\n", "a plain text first,", 7, "them, and a plain one after");
    int made = printf("%3d\n%3d\n", 1, 2);
    printf("%d\n", made);
    lines(50);
    lines(30000);
    for (int i = 0; i < 3000; i++) printf("%4d%c", i, i % 16 == 15 ? '\n' : ' ');
    printf("\n");
    /* (values that fit: Windows' old C library, which 32-bit programs have, takes 16 bits of others) */
    printf("%hhd %hhu %hhx %hhi\n", -3, 200, 10, 127);
    printf("%5hhd|%-5hhu|%02hhx|%d\n", -56, 44, 10, 5);
    return 0;
}
