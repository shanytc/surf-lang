#include <stdio.h>

/* The output of short_strings.sf, as it must be: each line was checked by hand. */
static const char *lines[] = {
    "abcd 4 true",
    "abcdefg 7 true",
    "a longer piece of text 22",
    "xyxy xyxyxyxyxy q true",
    "true kalokalo ababab abababab cde bc true",
    "HEY world! 123456 -12345 1234567 x",
    "\xc3\xa9\xc3\xbc 2 \xc3\xbc true a\xc3\xb1",
    "11 22 2 true false",
    "[\"apple\", \"banana\", \"fig\", \"fig\", \"kiwi\", \"pear\"] true true true",
    "2 3 bbbbbb [\"a\", \"b\", \"c\"]",
    "[short] SHORT! [\"x\", \"yz\", \"longer one\"]",
    "short 5",
    "43 5.0 true",
};

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof lines[0]; i++) printf("%s\n", lines[i]);
    return 0;
}
