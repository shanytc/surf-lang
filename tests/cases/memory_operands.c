#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int counter = 3;
int cell[2];
int steps[4] = {7, 100, 3, 200};

static void bump(void) { counter += 10; }

static int shifts(int a, int n, int b, int c) {
    int total = (int)((unsigned)a << n);
    total += a >> n;
    total ^= (int)((unsigned)c << n);
    total += b >> (n + 1);
    total -= (c >> n) * 3;
    return total + n;
}

static void peek(int label) {
    int seen = cell[1] * 10 + label;
    if (seen > 1000) seen = seen - 1000;
    if (label > 1 && cell[1] > 8) seen = seen + 100000;
    printf("peek %d %d\n", seen, counter);
}

static int pair(int *p) { return p[0] * 10 + p[1]; }

int main(void) {
    int row[6];
    for (int i = 0; i < 6; i++) row[i] = steps[i % 4] + i;
    printf("%d %d %d\n", pair(&row[0]), pair(&row[2]), pair(&row[4]));
    int *spot = &row[1];
    int at_first = *spot;
    spot = &row[4];
    int at_second = *spot;
    *spot = at_first + at_second;
    spot = &row[0];
    printf("%d %d %d %d\n", at_first, at_second, row[4], *spot);
    cell[1] = 7;
    peek(1);
    cell[1] = 9;
    peek(2);
    cell[1] = 120;
    peek(3);
    cell[1] = 0;
    int left = steps[0];
    int right = steps[1];
    for (int round = 0; round < 3; round++) {
        int kept = left;
        left = right;
        right = kept + round;
    }
    int one = steps[2];
    int two = left;
    int three = right;
    int was = one;
    one = two;
    two = three;
    three = was;
    int earlier = one;
    one = one * 2;
    printf("%d %d %d %d %d %d\n", left, right, one, two, three, earlier);
    int total_seen = 0;
    for (int k = 0; k < 4; k++) {
        int seen = cell[0];
        if (steps[k] > 50) cell[0] = seen + steps[k];
        total_seen = total_seen * 3 + cell[0] - seen;
        int far = k;
        if (steps[k] < 50) far = far + 10;
        total_seen += far;
    }
    printf("%d %d\n", total_seen, cell[0]);
    cell[0] = 0;
    int old = counter;
    counter = 5;
    if (old == 3) printf("was three\n");
    int before = counter;
    bump();
    int sum = 1000;
    sum += before;
    printf("%d %d\n", sum, counter);
    int *p = &steps[0];
    int first = *p;
    p = p + 1;
    if (first < *p) printf("rising %d %d\n", first, *p);
    int x = steps[1];
    counter = x - counter;
    printf("%d\n", counter);
    counter = counter - x;
    printf("%d\n", counter);
    counter -= steps[2];
    counter += x;
    printf("%d %s %s %s %s %s\n", counter, truth(x < counter), truth(counter < x), truth(x > counter), truth(steps[0] >= steps[2]), truth(steps[2] >= steps[0]));
    int flag = steps[2];
    flag = flag == 3;
    int big = steps[3];
    big = big > 150;
    int same = steps[0];
    same = same != same;
    printf("%d %d %d\n", flag, big, same);
    unsigned char bytes[4];
    signed char sbytes[4];
    int wide = steps[3] + 4396;
    bytes[0] = (unsigned char)wide;
    sbytes[0] = (signed char)wide;
    int back = bytes[0];
    int signed_back = sbytes[0];
    printf("%d %d\n", back, signed_back);
    bytes[1] = 44;
    sbytes[1] = -56;
    if (bytes[1] == 300) printf("a byte isn't 300\n");
    if (sbytes[1] == 200) printf("a signed byte isn't 200\n");
    if (bytes[0] < 100) printf("200 isn't below 100\n");
    if (bytes[0] > 100) printf("200 is above 100\n");
    if (sbytes[1] < 0 && bytes[1] != 0) printf("bytes compared\n");
    int *whole = &cell[0];
    unsigned char *part = (unsigned char *)whole;
    *whole = 287454020;
    *part = 85;
    printf("%d\n", cell[0]);
    *whole = 1;
    *whole = 2;
    printf("%d\n", cell[0]);
    printf("%d %d\n", shifts(steps[0], steps[2], steps[1], steps[3]), shifts(-steps[3], 2, steps[0], -9));
    return 0;
}
