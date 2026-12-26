#include <stdio.h>
#include <string.h>

static const char* blank(int k) {
    static const char* all[] = {" ", "\t", "\n", "\r\n", "  ", "\xc2\xa0", "\xe3\x80\x80", " \xe2\x80\x83\n", "   \t "};
    return all[k];
}

/* how many bytes of blank are at p, 0 if none */
static int space(const unsigned char* p) {
    if (*p == 32 || (*p >= 9 && *p <= 13)) return 1;
    if (p[0] == 0xc2 && (p[1] == 0xa0 || p[1] == 0x85)) return 2;
    if (p[0] == 0xe3 && p[1] == 0x80 && p[2] == 0x80) return 3;
    if (p[0] == 0xe2 && p[1] == 0x80 && p[2] >= 0x80 && p[2] <= 0x8a) return 3;
    return 0;
}

static int decode(const unsigned char** p) {
    int c = *(*p)++;
    if (c >= 0xc0) c = ((c & 31) << 6) | (*(*p)++ & 63);
    return c;
}

static unsigned shown(const char* text) {
    const unsigned char* p = (const unsigned char*)text;
    unsigned sum = 7;
    int words = 0;
    for (;;) {
        while (*p && space(p)) p += space(p);
        if (!*p) break;
        const unsigned char* start = p;
        int n = 0;
        while (*p && !space(p)) { decode(&p); n++; }
        sum = sum * 31 + n;
        while (start < p) sum = sum * 33 + decode(&start);
        words++;
    }
    printf("%d %u\n", words, sum);
    return sum;
}

int main(void) {
    unsigned all = 0;
    for (int size = 0; size < 21; size++)
        for (int kind = 0; kind < 9; kind++)
            for (int ends = 0; ends < 3; ends++) {
                char text[1000] = "", digit[2] = "0";
                if (ends == 1) strcat(text, blank(kind));
                for (int i = 0; i < 4; i++) {
                    if (i > 0) strcat(text, blank((kind + i) % 9));
                    for (int k = 0; k < size + i; k++) {
                        if ((k + size) % 13 == 5) { strcat(text, "\xc3\xa9"); } else { digit[0] = '0' + (k + i) % 10; strcat(text, digit); }
                    }
                }
                if (ends == 2) strcat(text, blank(kind));
                all = all * 3 + shown(text);
            }
    printf("%u\n", all);
    printf("[\x01" "a]\n[\x1f!]\n[~\x7f]\n[a]\n[b]\n[end]\n");
    printf("one\n");
    return 0;
}
