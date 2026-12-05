/* Mines in C, the same program as mines.sf, to compare the two compilers. A 16 x 16 field hides
 * 40 mines; each square shown tells how many of its eight neighbours hide one. Show every square
 * that hides none.
 *
 *   play:              gcc -o mines mines.c && ./mines
 *                      (type a column and a row to show a square, `f` before them to flag it:
 *                      `4 7`, `f 4 7`; `q` quits)
 *   watch it play:     gcc -DDEMO -o mines mines.c && ./mines
 *   for timing:        gcc -DDEMO -DROUNDS=20 ...   (the demo 20 times, printed once)
 *
 * The demo must print exactly what mines.sf's does (tests/demos.rs checks it). */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

#define SIZE 16
#define CELLS (SIZE * SIZE)
#define MINES 40
#define DEMO_SEED 777
#define DEMO_GAMES 40
#ifndef ROUNDS
#define ROUNDS 1
#endif

#define HIDDEN 0
#define SHOWN 1
#define FLAGGED 2

/* ---------------------------------------------------------------- random numbers */
typedef struct { int state; } Random;
static Random random_new(int seed) { Random r = {seed % 65537}; return r; }
static int below(Random *r, int limit) {
    r->state = (r->state * 75 + 74) % 65537;
    return r->state % limit;
}

/* ---------------------------------------------------------------- the field */
typedef struct {
    unsigned char mine[CELLS], state[CELLS], count[CELLS];
    int shown, flags, lost;
} Field;

static int distance(int a, int b) {
    int dx = a % SIZE - b % SIZE, dy = a / SIZE - b / SIZE;
    if (dx < 0) dx = -dx;
    if (dy < 0) dy = -dy;
    return dx > dy ? dx : dy;
}
/* the mines, anywhere but on the first square shown and next to it */
static void lay(Field *f, Random *rng, int first) {
    for (int i = 0; i < CELLS; i++) {
        f->mine[i] = 0;
        f->state[i] = HIDDEN;
    }
    f->shown = 0;
    f->flags = 0;
    f->lost = 0;
    int laid = 0;
    while (laid < MINES) {
        int at = below(rng, CELLS);
        if (f->mine[at] == 0 && distance(at, first) > 1) {
            f->mine[at] = 1;
            laid++;
        }
    }
    for (int y = 0; y < SIZE; y++)
        for (int x = 0; x < SIZE; x++) {
            int n = 0;
            for (int dy = -1; dy <= 1; dy++)
                for (int dx = -1; dx <= 1; dx++) {
                    int nx = x + dx, ny = y + dy;
                    if (nx >= 0 && nx < SIZE && ny >= 0 && ny < SIZE) n += f->mine[ny * SIZE + nx];
                }
            f->count[y * SIZE + x] = n - f->mine[y * SIZE + x];
        }
}
/* show a square; one with no mines around shows its neighbours too */
static void show(Field *f, int x, int y) {
    if (x < 0 || x >= SIZE || y < 0 || y >= SIZE) return;
    int at = y * SIZE + x;
    if (f->state[at] != HIDDEN) return;
    f->state[at] = SHOWN;
    f->shown++;
    if (f->mine[at]) {
        f->lost = 1;
        return;
    }
    if (f->count[at] == 0)
        for (int dy = -1; dy <= 1; dy++)
            for (int dx = -1; dx <= 1; dx++)
                if (dx != 0 || dy != 0) show(f, x + dx, y + dy);
}
static int won(const Field *f) { return f->lost == 0 && f->shown == CELLS - MINES; }

/* ---------------------------------------------------------------- the player of the demo */
/* one round of rules over the field: a number with as many flags around it as it says shows its
 * other hidden neighbours; one with as many hidden neighbours and flags as it says flags them.
 * Returns how many squares it shows or flags. */
static int deduce(Field *f) {
    int moves = 0;
    for (int y = 0; y < SIZE; y++)
        for (int x = 0; x < SIZE; x++) {
            int at = y * SIZE + x;
            if (f->state[at] != SHOWN || f->count[at] == 0) continue;
            int hidden = 0, flagged = 0;
            for (int dy = -1; dy <= 1; dy++)
                for (int dx = -1; dx <= 1; dx++) {
                    int nx = x + dx, ny = y + dy;
                    if (nx < 0 || nx >= SIZE || ny < 0 || ny >= SIZE) continue;
                    int s = f->state[ny * SIZE + nx];
                    if (s == HIDDEN) hidden++;
                    if (s == FLAGGED) flagged++;
                }
            if (hidden == 0) continue;
            int count = f->count[at];
            int flag = hidden + flagged == count;
            if (flagged != count && !flag) continue;
            for (int dy = -1; dy <= 1; dy++)
                for (int dx = -1; dx <= 1; dx++) {
                    int nx = x + dx, ny = y + dy;
                    if (nx < 0 || nx >= SIZE || ny < 0 || ny >= SIZE) continue;
                    if (f->state[ny * SIZE + nx] != HIDDEN) continue;
                    if (flag) {
                        f->state[ny * SIZE + nx] = FLAGGED;
                        f->flags++;
                    } else {
                        show(f, nx, ny);
                    }
                    moves++;
                }
        }
    return moves;
}
/* a game: the rules while they find something, a guess when they don't. Returns the guesses. */
static int play(Field *f, Random *rng) {
    int first = below(rng, CELLS);
    lay(f, rng, first);
    show(f, first % SIZE, first / SIZE);
    int guesses = 0;
    while (f->lost == 0 && !won(f)) {
        if (deduce(f) > 0) continue;
        int at = below(rng, CELLS);
        while (f->state[at] != HIDDEN) at = (at + 1) % CELLS;
        show(f, at % SIZE, at / SIZE);
        guesses++;
    }
    return guesses;
}

/* ---------------------------------------------------------------- drawing */
static void draw(const Field *f) {
    char line[SIZE * 2 + 8];
    printf("    ");
    for (int x = 0; x < SIZE; x++) printf("%2d", x % 10);
    printf("\n");
    for (int y = 0; y < SIZE; y++) {
        int at = y * SIZE;
        int n = 0;
        for (int x = 0; x < SIZE; x++) {
            char c = '.';
            int s = f->state[at + x];
            if (s == FLAGGED) c = 'F';
            else if (s == SHOWN && f->mine[at + x]) c = '*';
            else if (s == SHOWN && f->count[at + x] == 0) c = ' ';
            else if (s == SHOWN) c = (char)('0' + f->count[at + x]);
            else if (f->lost && f->mine[at + x]) c = 'o';
            line[n] = ' ';
            line[n + 1] = c;
            n += 2;
        }
        line[n] = 0;
        printf("%3d %s\n", y, line);
    }
    printf("Shown %d of %d  Flags %d of %d\n", f->shown, CELLS - MINES, f->flags, MINES);
}

/* ---------------------------------------------------------------- the keyboard */
/* the next number typed on the line, or -1 at its end; `c` holds the character after it */
static int number(int *c) {
    while (*c == ' ' || *c == '\t') *c = getchar();
    if (*c < '0' || *c > '9') return -1;
    int n = 0;
    while (*c >= '0' && *c <= '9') {
        n = n * 10 + *c - (int)'0';
        *c = getchar();
    }
    return n;
}

/* ---------------------------------------------------------------- the game */
int main(void) {
    Field f;
#ifdef DEMO
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        int shown = round == ROUNDS - 1;
        Random rng = random_new(DEMO_SEED);
        int wins = 0, guesses = 0;
        for (int game = 1; game <= DEMO_GAMES; game++) {
            int g = play(&f, &rng);
            guesses += g;
            if (won(&f)) wins++;
            checksum = (checksum * 31 + f.shown * 3 + f.flags * 5 + g) % 1000003;
            if (shown && game <= 2) draw(&f);
            if (shown) printf("Game %2d: %s, %3d squares shown, %2d flags, %d guesses\n", game, won(&f) ? "won " : "lost", f.shown, f.flags, g);
        }
        if (shown) printf("Won %d of %d games, %d guesses\n", wins, DEMO_GAMES, guesses);
    }
    printf("Checksum %d\n", checksum);
#else
    Random rng = random_new((int)time(0));
    int first = -1;
    for (int i = 0; i < CELLS; i++) {
        f.state[i] = HIDDEN;
        f.mine[i] = 0;
    }
    f.shown = 0;
    f.flags = 0;
    f.lost = 0;
    while (f.lost == 0 && !won(&f)) {
        draw(&f);
        printf("> ");
        fflush(0);
        int c = getchar();
        while (c == ' ') c = getchar();
        if (c == -1 || c == 'q') break;
        int flag = c == 'f';
        if (flag) c = getchar();
        int x = number(&c), y = number(&c);
        while (c != '\n' && c != -1) c = getchar();
        if (x < 0 || y < 0 || x >= SIZE || y >= SIZE) {
            printf("a column and a row, 0 to %d\n", SIZE - 1);
            continue;
        }
        int at = y * SIZE + x;
        if (flag && f.state[at] == HIDDEN) {
            f.state[at] = FLAGGED;
            f.flags++;
        } else if (flag && f.state[at] == FLAGGED) {
            f.state[at] = HIDDEN;
            f.flags--;
        } else if (!flag) {
            if (first < 0) {
                first = at;
                lay(&f, &rng, first);
            }
            show(&f, x, y);
        }
    }
    draw(&f);
    if (won(&f)) printf("Cleared!\n");
    if (f.lost) printf("Boom.\n");
#endif
    return 0;
}
