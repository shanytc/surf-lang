// A double's 0 written to the frame in a loop that does nothing else with it there: kept as a double all the same. (The
// means of a matrix's lines, a line at a time in pieces; on Linux every double is written to the frame around a call.)
#include <stdio.h>

int main(void) {
    for (int cols = 1; cols < 6; cols++) {
        for (int i = 0; i < 3; i++) {
            double total = 0.0;
            for (int j = 0; j < cols; j++) { total += (i * cols + j) * 7 % 41; }
            printf("%.6f ", total / cols);
        }
        printf("\n");
    }
    return 0;
}
