int square(int x) {
    return x * x;
}

int main(void) {
    int total = 0, i = 0;
    while (i < 10) {
        total += square(i);
        i += 1;
    }
    return 0;
}
