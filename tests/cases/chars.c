#include <stdio.h>
#include <stdlib.h>

/* A Surf `char` is a Unicode character (an int here); `print` shows it as UTF-8 text. */
static const char *ch(int c) {
    static char buffers[8][5];
    static int next;
    char *b = buffers[next++ % 8];
    if (c < 0x80) {
        b[0] = (char)c;
        b[1] = 0;
    } else if (c < 0x800) {
        b[0] = (char)(0xC0 | (c >> 6));
        b[1] = (char)(0x80 | (c & 63));
        b[2] = 0;
    } else if (c < 0x10000) {
        b[0] = (char)(0xE0 | (c >> 12));
        b[1] = (char)(0x80 | ((c >> 6) & 63));
        b[2] = (char)(0x80 | (c & 63));
        b[3] = 0;
    } else {
        b[0] = (char)(0xF0 | (c >> 18));
        b[1] = (char)(0x80 | ((c >> 12) & 63));
        b[2] = (char)(0x80 | ((c >> 6) & 63));
        b[3] = (char)(0x80 | (c & 63));
        b[4] = 0;
    }
    return b;
}

static const char *truth(int value) { return value ? "true" : "false"; }

int upper(int c) {
    if ('a' <= c && c <= 'z') {
        return c - ('a' - 'A');
    }
    return c;
}

int length(const unsigned char *s) {
    int n = 0;
    while (s[n] != 0) {
        n++;
    }
    return n;
}

int digit_value(int c) {
    return c - '0';
}

unsigned char low_byte(int n) {
    return (unsigned char)n;
}

int main(void) {
    int c = 'a';
    int d = c + 2;
    int e = 'e';
    printf("%s %s %s %d\n", ch(c), ch(d), ch(e), d - c);
    printf("%s%s%s\n", ch('S'), ch('u'), ch('r'));
    printf("%s\n", ch(upper('q')));
    printf("%d %d\n", digit_value('7'), '9' - '0');
    int later = 'y' > 'b' && 'A' < 'a';
    printf("%s\n", truth(later));

    printf("%s %s %s %s %d\n", ch(65), ch(66), ch(67), ch(68), 'E');
    printf("%d %d\n", 'F', 'G');

    printf("[%s][%s][%s]\n", ch('\t'), ch('\''), ch('\\'));
    printf("%s %s %s\n", ch(0xE9), ch(0x20AC), ch(0x1F600));
    printf("%d %d\n", 0xE9, 0x1F600);
    printf("caf%s A\n", ch(0xE9));

    const unsigned char *s = (const unsigned char *)"Surf";
    printf("%d %s %d\n", s[0], ch(s[1]), length(s));
    for (int i = 0; i < length(s); i++) {
        printf("%s\n", ch(upper(s[i])));
    }

    unsigned char b = 250;
    b += 10;
    signed char i = 127;
    i++;
    unsigned char big = 255;
    signed char small = -128;
    printf("%d %d %d %d\n", b, i, big + 1, small - 1);
    printf("%d %d\n", low_byte(300), (unsigned char)300);
    printf("%d %d\n", (unsigned char)-1, (signed char)200);
    printf("%d\n", 'A' + 1);
    printf("%d\n", ((unsigned char)300 & 15) + (unsigned char)(-1));

    unsigned char *buf = malloc(8);
    buf[0] = 'H';
    buf[1] = 'i';
    buf[2] = '!';
    buf[3] = 0;
    printf("%s\n", buf);
    printf("%s has %d bytes\n", buf, length(buf));
    unsigned char *copy = malloc(8);
    for (int k = 0; k <= length(s); k++) {
        copy[k] = s[k];
    }
    copy[0] = 's';
    printf("%s\n", copy);
    unsigned char *p = copy + 2;
    printf("%s %d\n", ch(*p), (int)(p - copy));
    signed char *sgn = malloc(2);
    sgn[0] = 100;
    sgn[0] += 100;
    printf("%d\n", sgn[0]);

    const unsigned char *accent = (const unsigned char *)"\xc3\xa9";
    unsigned char *hi = malloc(2);
    hi[0] = 200;
    printf("%d %d %d\n", accent[0], accent[1], hi[0]);

    int next = 'a' + 1;
    int gap = 'z' - 'a';
    printf("%s %d\n", ch(next), gap);
    printf("%c%c\n", 72, 105);

    int *text = malloc(3 * sizeof(int));
    text[0] = 0xF6;
    text[1] = 'k';
    text[2] = 0x1F600;
    printf("%s%s%s %d\n", ch(text[0]), ch(text[1]), ch(text[2]), (int)sizeof(int) * 3);

    unsigned char v = 7;
    unsigned char *pv = &v;
    *pv = 255;
    int x = -1;
    int *px = &x;
    *px = 5;
    printf("%d %s\n", v, truth(x == 5));
    return 0;
}
