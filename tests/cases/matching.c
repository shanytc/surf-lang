#include <stdio.h>

/* The output of matching.sf, as it must be: each line was checked by hand. Its last line is a
 * machine run by a `switch` whose cases fall through, written here as it is there. */
static const char *lines[] = {
    "0 zero",
    "1 small",
    "2 small",
    "5 digit",
    "42 tens(42)",
    "500 many",
    "5000 huge",
    "11 10 100 100 1005 0 -1",
    "warm cool lowthreeother onefewsomelots 12",
    "red blue AB?CF",
    "7 minus 7 'hi' sum op * end",
    "origin, y axis at 4, x axis at 3, diagonal, elsewhere",
    "agreed",
    "ld_U? 30 yes two in the middle",
    "odd lucky 700 10 4 both",
    "312 7",
};

int main(void) {
    for (unsigned i = 0; i < sizeof lines / sizeof *lines; i++) puts(lines[i]);
    int state = 0;
    int sum = 0;
    for (int step = 0; step < 5000; step++) {
        switch (state) {
        case 0:
            sum += 1;
            state = step % 5 == 0 ? 3 : 1;
            break;
        case 1:
            sum += 2;
        case 2:
            sum += step % 7;
            state = (state + step) % 4;
            break;
        case 3:
            if (step % 2 == 0) {
                state = 0;
                break;
            }
            sum -= 1;
        default:
            state = step % 3;
        }
        sum = sum % 1000003;
    }
    printf("%d %d\n", sum, state);
    return 0;
}
