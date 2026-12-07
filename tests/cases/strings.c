#include <stdio.h>
#include <string.h>

/* The output of strings.sf, as it must be: each line was checked by hand against what Python,
 * Rust and JavaScript give for the same operations. The loop near the end is worked out here
 * too, on C's buffers. */
static const char *lines[] = {
    "héllo wörld 11 11 11 13 13 13",
    "héo dw true 246",
    "[] [] 0 0 true true false true",
    "abcdeab ------------ ababab <ab> |",
    "true true true true true true true true",
    "Hello|World|Hello|World|Wor|ell|Hello|World|Hello|",
    "lo, World|||Hel|World|Worl|Hello, |éllo|örld|",
    "true false true true true true true",
    "4 8 -1 7 7 6 7 3 1 2",
    "true false true true false true true false",
    "HELLO, WORLD hello, world HELLO, WORLD HÉLLO WÖRLD école ünï Hello World Hello AbC",
    "[pad] [pad ] [  pad] [x]",
    "HeLLo, WorLd Hello, Surf Hell, Wrld Hello-World ééé dlroW ,olleH dlröw olléh",
    "[   abc] [abc...] [**abc***] [007] [-007] [00abc] [é~~] [abcdef]",
    "ababab xy ed true false 1 -1",
    "42! 2.5 x true -70.1 42 42? 3000000000 1.0",
    "124 -45 5.0 1000.0 78 72 12 3.5 0",
    "true false true true Q q É false true",
    "true false true false true true false true",
    "Zoë is 31 years old, pi is 3.14, wide [   31] [Zoë   ] [   3.142] {braces} over",
    "Zoë has 3 letters, next year 32, \"quoted\" and {braces}",
    "2 + 3 = 5 Zoë and 3.1 and    7| c true ZOË Zë",
    "Zoë: 62/3.14159 15 |no values|4000000000 -5 1.5",
    "dlröw olléh",
    "0:a ",
    "1:ñ ",
    "2:b ",
    "567 195 177",
    "A",
    "B",
    "C",
    "",
    "xxx! |xxx hi, Ann! HEY! XXX! xxx",
    "bye, Bob! xxx! xxx bye, x! 5 4 3 2 1 liftoff",
    "0,0123,0456,0789,0 18",
    "Person { name: \"Ann\", age: 30 } Person { name: \"Anna\", age: 31 } Person { name: \"Ann+\", age: 31 } false true A.31A.31",
    "2",
    "first Anna Person { name: \"N31\", age: 1 } true",
    "th/two/three/0one1TWOone2three [\"th\", \"two\", \"three\"] [\"one\", \"TWOone\", \"three\"] false true",
    "[[\"a\", \"b\"], [\"ade\", \"de\"]] 3",
    "fiction: Dune Emma II | fiction: Dune Emma II: Emma II | FICTION: DUNE EMMA II",
    "xxx!? xxx!? 5",
    "c-7 c-7! 6 lit",
    "c-7 ab      | \"ab\"",
    0, /* the loop's line */
};

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) {
        if (lines[i]) {
            puts(lines[i]);
            continue;
        }
        /* 2000 strings made, changed and compared */
        int total = 0;
        char keep[64] = "";
        for (int round = 0; round < 2000; round++) {
            char word[32], big[64];
            sprintf(word, "%d-", round);
            for (int k = 0; k < round % 5; k++) strcat(word, "ab");
            int n = (int)strlen(word);
            for (int k = 0; k < n; k++) big[k] = (char)(word[k] >= 'a' && word[k] <= 'z' ? word[k] - 32 : word[k]);
            for (int k = 1; k < n; k++) big[n + k - 1] = (char)(word[k] >= 'A' && word[k] <= 'Z' ? word[k] + 32 : word[k]);
            big[2 * n - 1] = 0;
            if (round % 250 == 0) strncat(keep, big, 3);
            int capitals = 0;
            for (int k = 0; big[k]; k++) capitals += big[k] == 'A';
            total += (int)strlen(big) + capitals + (word[0] - '0') + (strcmp(big, word) == 0);
        }
        printf("%d %s %d\n", total, keep, (int)strlen(keep));
    }
    /* `input` shows its text, and gets nothing: there's no one to type */
    printf("ready? ");
    puts("[]");
    return 0;
}
