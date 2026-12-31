// C's library: texts, memory, numbers in texts, characters.
#include <ctype.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    char s[40] = "one two  three";
    printf("%zu %d %d\n", strlen(s), strcmp("abc", "abd") < 0, strncmp("abcx", "abcy", 3));
    strcat(s, " four");
    strncat(s, " fifth", 3);
    puts(s);
    printf("%s %s %s\n", strchr(s, 't'), strrchr(s, 't'), strstr(s, "thr"));
    printf("%d %d\n", strchr(s, 'z') == NULL, (int)strcspn(s, " "));
    for (char *w = strtok(s, " "); w; w = strtok(NULL, " ")) printf("(%s)", w);
    puts("");
    char *end;
    printf("%d %ld %ld %lu\n", atoi("  42x"), strtol("0x1fz", &end, 0), strtol("-777", NULL, 8), strtoul("4000000000", NULL, 10));
    puts(end);
    printf("%lld %llu\n", strtoll("-9000000000", NULL, 10), strtoull("18000000000000000000", NULL, 10));
    printf("%g %g %g\n", atof("2.5e3"), strtod("1e-3abc", &end), strtod("-.5", NULL));
    puts(end);
    int a = 0, b = 0;
    char word[10];
    printf("%d\n", sscanf("12 abc 0x1F", "%d %9s %x", &a, word, &b));
    printf("%d %s %d\n", a, word, b);
    printf("%d %d %d %d\n", !!isdigit('5'), !!isalpha('5'), toupper('q'), tolower('Q'));
    int upper = 0, spaces = 0;
    for (int c = 0; c < 128; c++) upper += !!isupper(c), spaces += !!isspace(c);
    printf("%d %d\n", upper, spaces);
    unsigned char block[16];
    memset(block, 0xAB, 16);
    memmove(block + 2, block, 4);
    block[0] = 1;
    memcpy(block + 8, block, 3);
    for (int i = 0; i < 16; i++) printf("%02x", block[i]);
    puts("");
    printf("%d %d\n", memcmp("aa", "ab", 2) < 0, *(char *)memchr("hello", 'l', 5));
    int *n = calloc(4, sizeof *n);
    n = realloc(n, 8 * sizeof *n);
    n[7] = 9;
    printf("%d %d\n", n[3], n[7]);
    free(n);
    div_t d = div(17, 5);
    printf("%d %d %d %ld\n", d.quot, d.rem, abs(-3), labs(-4L));
    int key = 30, sorted[] = {10, 20, 30, 40};
    int cmp(const void *, const void *);
    int *found = bsearch(&key, sorted, 4, sizeof *sorted, cmp);
    printf("%td\n", found - sorted);
    errno = 0;
    FILE *f = fopen("no such file here", "r");
    printf("%d %d\n", f == NULL, errno == ENOENT);
    f = tmpfile();
    if (f) {
        fputs("line one\nline two\n", f);
        fprintf(f, "%d\n", 33);
        rewind(f);
        char line[32];
        int lines = 0;
        while (fgets(line, sizeof line, f)) lines++, line[strcspn(line, "\r\n")] = 0, printf("%s;", line);
        printf("%d %d\n", lines, feof(f) != 0);
        fclose(f);
    }
    exit(3);
}
int cmp(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }
