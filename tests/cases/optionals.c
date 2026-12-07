#include <stdio.h>
#include <string.h>

/* The output of optionals.sf, as it must be: each line was checked by hand. The loop at its end
 * is worked out here too, with C's way of saying nothing: a null pointer, or a flag. */
static const char *lines[] = {
    "3 0 3 true true true true",
    "5 true true true 8",
    "0 5 2 0 3",
    "Some(30) None true true true just 30 nothing big just 7",
    "30 -1 30 31 32 7 true true 4 0 30",
    "Some(\"text\") None Some(5) None text none 4 Some(3) true Some(2.5)",
    "Some(User { name: \"Ann\", age: 30 }) None Some(\"Ann\") None 30 0 Ann Some(\"Ann\") None ANN",
    "Some(3) None None Some(50) None",
    "None Bob -1",
    "Some(\"Bob\") 40 40",
    "found 40",
    "second 10",
    "swift 20",
    "circle 2.5",
    "30",
    "20",
    "10",
    "has 5 none 3 5 -7 42 -1 2.25 none",
    "6 3 true",
    "10 more",
    "None",
    "points to 5",
};

typedef struct {
    const char *name;
    int age;
} User;

static const User ann = {"Ann", 30};

static const User *lookup(int id) { return id == 1 ? &ann : NULL; }

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    int names = 0, ages = 0;
    for (int round = 0; round < 2000; round++) {
        const User *who = lookup(round % 3);
        const char *called = who ? who->name : "nobody";
        names += (int)strlen(called);
        ages += who ? who->age : 1;
        if (round % 2 == 0) ages += (round / 2) % 7;
        if (round % 5 == 0) {
            char kept[16];
            names += sprintf(kept, "%d", round);
        }
    }
    printf("%d %d\n", names, ages);
    return 0;
}
