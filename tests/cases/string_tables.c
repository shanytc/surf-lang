/* Global arrays of strings written in the code (see string_tables.sf) */
#include <stdio.h>
#include <string.h>
#include <stdlib.h>

const char *NAMES[6] = {"bubble", "insertion", "", "selection", "quick", "héllo wörld"};
const char *SHORT[1] = {"x"};
const char *MADE[2] = {"one", "two"};
static const char *last = "";
static const char *title = "";
static const char *later = "";

static void show(int i) {
    printf("%d [%s] %d\n", i, NAMES[i], (int)strlen(NAMES[i]));
}

int main(void) {
    printf("[%s]\n", later);
    later = NAMES[4];
    printf("[%s]\n", later);
    for (int i = 0; i < 6; i++) show(i);
    title = NAMES[3];
    NAMES[3] = "merge";
    printf("%s %s %s\n", title, NAMES[3], SHORT[0]);
    const char *t = NAMES[0];
    NAMES[0] = NAMES[1];
    NAMES[1] = t;
    for (int i = 0; i < 6; i++) show(i);
    SHORT[0] = title;
    printf("%s %s\n", SHORT[0], title);
    for (int i = 0; i < 4; i++) {
        char *s = malloc(64);
        snprintf(s, 64, "%s!%d", NAMES[i], i);
        MADE[i % 2] = s;
        char *l = malloc(64);
        snprintf(l, 64, "%s?", MADE[(i + 1) % 2]);
        last = l;
        printf("%s %s %s %s\n", MADE[0], MADE[1], last, "gone");
    }
    return 0;
}
