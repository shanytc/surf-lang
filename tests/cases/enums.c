#include <stdio.h>
#include <string.h>

/* The output of enums.sf, as it must be: each line was checked by hand. The loop at its end is
 * worked out here too, with C's own enum, struct and switch. */
static const char *lines[] = {
    "Red Blue Green true true true High true",
    "0 6 6 true false Green Blue 4",
    "Red Blue 5 2 Red! Blue and Green 1001000",
    "West North East [North, South] Pixel { at: Point { x: 1, y: 2 }, color: Blue }",
    "PLUM 3 true false PEAR 2 Tuesday 2 7",
    "up down true true left true false Loud ff pp?",
    "nothing | Empty | 0.0",
    "a circle | Circle(2.0) | 12.0",
    "a big circle | Circle(20.0) | 1200.0",
    "3 by 4 | Rect { w: 3, h: 4 } | 12.0",
    "a strip 9 long | Rect { w: 9, h: 1 } | 9.0",
    "from the origin to 5,6 | Line(Point { x: 0, y: 0 }, Point { x: 5, y: 6 }) | 0.0",
    "a line of 3 | Line(Point { x: 1, y: 1 }, Point { x: 4, y: 1 }) | 0.0",
    "says hi! | Label(\"hi!\") | 0.0",
    "true false true true false Circle(3.0) Rect { w: 3, h: 6 } Label(\"abab\") Empty",
    "Label(\"kept 12.0\") Label(\"kept 12.0kept 12.0\") says kept 12.0kept 12.0",
};

typedef enum { North, East, South, West } Dir;
static const char *dir_names[] = {"North", "East", "South", "West"};

typedef enum { Empty, Circle, Rect, Label } Kind;
typedef struct {
    Kind kind;
    double r;
    int w, h;
    char text[32];
} Shape;

static Shape grow(Shape s, int by) {
    switch (s.kind) {
    case Circle:
        s.r *= by;
        break;
    case Rect:
        s.w *= by;
        s.h *= by;
        break;
    case Label: {
        char once[32];
        strcpy(once, s.text);
        s.text[0] = 0;
        for (int i = 0; i < by; i++) strcat(s.text, once);
        break;
    }
    default:
        break;
    }
    return s;
}

static double area(Shape s) {
    switch (s.kind) {
    case Circle:
        return 3.0 * s.r * s.r;
    case Rect:
        return (double)(s.w * s.h);
    default:
        return 0.0;
    }
}

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    double total = 0.0;
    int texts = 0;
    Dir state = North;
    for (int round = 0; round < 3000; round++) {
        Shape s = {Empty, 0.0, 0, 0, ""};
        switch (round % 4) {
        case 0:
            s.kind = Circle;
            s.r = (double)(round % 7);
            break;
        case 1:
            s.kind = Rect;
            s.w = round % 5;
            s.h = round % 3;
            break;
        case 2:
            s.kind = Label;
            sprintf(s.text, "%d", round);
            break;
        }
        Shape bigger = grow(s, 2);
        total += area(bigger);
        switch (bigger.kind) {
        case Label:
            texts += (int)strlen(bigger.text);
            break;
        case Empty:
            state = (Dir)((state + 1) % 4);
            break;
        default:
            break;
        }
        if (round % 1000 == 999) printf("%d %.1f %d %s\n", round + 1, total, texts, dir_names[state]);
    }
    return 0;
}
