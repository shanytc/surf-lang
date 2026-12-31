/* a call through a function pointer as the last thing done, only where there is one */
#include <stdio.h>
typedef struct { const char *name; void (*done)(int); int (*give)(int); } Way;
static void shown(int n) { printf("shown %d\n", n); }
static int twice(int n) { return 2 * n; }
static Way ways[] = {{"both", shown, twice}, {"none", 0, 0}, {"one", shown, 0}};
static void finish(Way *w, int n) { if (w->done) w->done(n); }
static int given(Way *w, int n) { return w->give ? w->give(n) : -1; }
static void first(int which) { if (ways[which].done == 0) return; ways[which].done(which); }
int main(void) {
    for (volatile int i = 0; i < 3; i++) { finish(&ways[i], i + 10); printf("%s %d\n", ways[i].name, given(&ways[i], i + 20)); first(i); }
    return 0;
}
