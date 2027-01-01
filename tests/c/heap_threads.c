#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>
#include <process.h>
#define N 200
#define THREADS 8
static unsigned char *volatile given[THREADS][N];
static volatile LONG wrong;
static unsigned __stdcall work(void *p) {
    int me = (int)(size_t)p; unsigned seed = me * 77 + 1;
    unsigned char *held[N] = {0}; unsigned size[N] = {0};
    for (int round = 0; round < 60000; round++) {
        seed = seed * 1103515245u + 12345u; int i = (seed >> 8) % N; unsigned n = (seed >> 16) % 600 + 8;
        if (held[i]) {
            for (unsigned k = 8; k < size[i]; k++) if (held[i][k] != (unsigned char)(me + i + k)) { InterlockedIncrement(&wrong); break; }
            if (round % 3) free(held[i]);
            else { unsigned char *was = InterlockedExchangePointer((void *volatile *)&given[(me + 1) % THREADS][i], held[i]); free(was); }
            held[i] = NULL;
        } else {
            held[i] = malloc(n); size[i] = n;
            for (unsigned k = 8; k < n; k++) held[i][k] = (unsigned char)(me + i + k);
        }
    }
    for (int i = 0; i < N; i++) free(held[i]);
    return 0;
}
int main(void) {
    char *before = malloc(30); strcpy(before, "made before the threads");
    HANDLE t[THREADS];
    for (int i = 0; i < THREADS; i++) t[i] = (HANDLE)_beginthreadex(NULL, 0, work, (void *)(size_t)i, 0, NULL);
    WaitForMultipleObjects(THREADS, t, TRUE, INFINITE);
    for (int i = 0; i < THREADS; i++) for (int k = 0; k < N; k++) free(given[i][k]);
    printf("%s, %d wrong\n", before, (int)wrong); free(before); before = malloc(30); free(before);
    return 0;
}
