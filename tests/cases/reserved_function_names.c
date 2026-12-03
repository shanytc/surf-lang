#include <stdio.h>

int add(int a, int b) {
    return a + b;
}

int sub(int a, int b) {
    return a - b;
}

int mul(int a, int b) {
    return a * b;
}

int push(int x) {
    return x + 1;
}

int label(int x) {
    return x * 10;
}

int offset(int x) {
    return x - 1;
}

int dword(int x) {
    return x + 100;
}

int section(int x) {
    return x + 1000;
}

int main(void) {
    printf("%d %d %d\n", add(2, 3), sub(9, 4), mul(6, 7));
    printf("%d %d %d %d %d\n", push(1), label(2), offset(3), dword(4), section(5));
    return 0;
}
