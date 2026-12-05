/* Blocks: a falling-blocks game in C, the same program as blocks.sf, to compare the two compilers.
 * Pieces of four squares fall into a well 10 wide and 20 deep; a row that fills goes.
 *
 *   play:              gcc -o blocks blocks.c && ./blocks
 *                      (a / d or arrows: move, w or up: turn, s or down: down, space: drop, q: quit)
 *   watch a demo game: gcc -DDEMO -o blocks blocks.c && ./blocks
 *   for timing:        gcc -DDEMO -DROUNDS=50 ...   (the demo 50 times, printed once)
 *
 * The demo must print exactly what blocks.sf's does (tests/demos.rs checks it). */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#ifdef _WIN32
#include <conio.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

#define WIDTH 10
#define HEIGHT 20
#define CELLS (WIDTH * HEIGHT)
#define DEMO_SEED 4242
#define DEMO_PIECES 500
#define DRAW_EVERY 125
#define TICK_MS 40
#define FALL_TICKS 12
#ifndef ROUNDS
#define ROUNDS 1
#endif

#define NONE -1
#define LEFT 0
#define RIGHT 1
#define TURN 2
#define DOWN 3
#define DROP 4
#define QUIT 5

/* each piece in each of its four turns: the squares it covers in a 4 x 4 box, one bit each, the
 * top left square in bit 15 */
static const int SHAPES[28] = {
    0x0F00, 0x2222, 0x00F0, 0x4444,
    0x8E00, 0x6440, 0x0E20, 0x44C0,
    0x2E00, 0x4460, 0x0E80, 0xC440,
    0x6600, 0x6600, 0x6600, 0x6600,
    0x6C00, 0x4620, 0x06C0, 0x8C40,
    0x4E00, 0x4640, 0x0E40, 0x4C40,
    0xC600, 0x2640, 0x0C60, 0x4C80,
};

/* ---------------------------------------------------------------- random numbers */
typedef struct { int state; } Random;
static Random random_new(int seed) { Random r = {seed % 65537}; return r; }
static int below(Random *r, int limit) {
    r->state = (r->state * 75 + 74) % 65537;
    return r->state % limit;
}

/* ---------------------------------------------------------------- the well */
typedef struct {
    unsigned char cells[CELLS];
    int piece, turn, x, y;
    int score, lines, pieces, over;
} Game;

static void reset(Game *g) {
    for (int i = 0; i < CELLS; i++) g->cells[i] = 0;
    g->piece = 0; g->turn = 0; g->x = 0; g->y = 0;
    g->score = 0; g->lines = 0; g->pieces = 0; g->over = 0;
}
static int covers(int piece, int turn, int row, int col) {
    return (SHAPES[piece * 4 + turn] >> (15 - row * 4 - col)) & 1;
}
/* whether the piece fits with its box's top left at (x, y): inside the well, on empty squares */
static int fits(const Game *g, int turn, int x, int y) {
    for (int row = 0; row < 4; row++)
        for (int col = 0; col < 4; col++) {
            if (!covers(g->piece, turn, row, col)) continue;
            int cx = x + col, cy = y + row;
            if (cx < 0 || cx >= WIDTH || cy >= HEIGHT) return 0;
            if (cy >= 0 && g->cells[cy * WIDTH + cx] != 0) return 0;
        }
    return 1;
}
static void spawn(Game *g, Random *rng) {
    g->piece = below(rng, 7);
    g->turn = 0;
    g->x = WIDTH / 2 - 2;
    g->y = 0;
    g->pieces++;
    if (!fits(g, g->turn, g->x, g->y)) g->over = 1;
}
static void fall(Game *g) {
    while (fits(g, g->turn, g->x, g->y + 1)) g->y++;
}
/* the piece becomes part of the well; full rows go, and those above come down */
static void land(Game *g) {
    for (int row = 0; row < 4; row++)
        for (int col = 0; col < 4; col++)
            if (covers(g->piece, g->turn, row, col) && g->y + row >= 0)
                g->cells[(g->y + row) * WIDTH + g->x + col] = 1 + g->piece;
    int cleared = 0;
    int y = HEIGHT - 1;
    while (y >= 0) {
        int full = 1;
        for (int x = 0; x < WIDTH; x++)
            if (g->cells[y * WIDTH + x] == 0) full = 0;
        if (full) {
            for (int above = y; above > 0; above--)
                for (int x = 0; x < WIDTH; x++) g->cells[above * WIDTH + x] = g->cells[(above - 1) * WIDTH + x];
            for (int x = 0; x < WIDTH; x++) g->cells[x] = 0;
            cleared++;
        } else {
            y--;
        }
    }
    g->lines += cleared;
    g->score += cleared * cleared * 100;
}

/* ---------------------------------------------------------------- the player of the demo */
/* how good the well would be with the piece landed at (x, y): rows it fills are good; height,
 * holes (empty squares under full ones) and steps between columns are bad */
static int rate(const Game *g, int turn, int x, int y) {
    unsigned char well[CELLS];
    for (int i = 0; i < CELLS; i++) well[i] = g->cells[i];
    for (int row = 0; row < 4; row++)
        for (int col = 0; col < 4; col++)
            if (covers(g->piece, turn, row, col) && y + row >= 0) well[(y + row) * WIDTH + x + col] = 1;
    int complete = 0;
    for (int row = 0; row < HEIGHT; row++) {
        int full = 1;
        for (int col = 0; col < WIDTH; col++)
            if (well[row * WIDTH + col] == 0) full = 0;
        complete += full;
    }
    int height = 0, holes = 0, steps = 0, last = -1;
    for (int col = 0; col < WIDTH; col++) {
        int top = 0;
        while (top < HEIGHT && well[top * WIDTH + col] == 0) top++;
        int h = HEIGHT - top;
        height += h;
        for (int row = top + 1; row < HEIGHT; row++)
            if (well[row * WIDTH + col] == 0) holes++;
        if (last >= 0) steps += h > last ? h - last : last - h;
        last = h;
    }
    return complete * 76 - height * 51 - holes * 36 - steps * 18;
}
/* turn and move the piece to where it rates best */
static void choose(Game *g) {
    int best = -1000000, best_turn = g->turn, best_x = g->x;
    for (int turn = 0; turn < 4; turn++)
        for (int x = -2; x < WIDTH; x++) {
            if (!fits(g, turn, x, g->y)) continue;
            int y = g->y;
            while (fits(g, turn, x, y + 1)) y++;
            int r = rate(g, turn, x, y);
            if (r > best) {
                best = r;
                best_turn = turn;
                best_x = x;
            }
        }
    g->turn = best_turn;
    g->x = best_x;
}

/* ---------------------------------------------------------------- drawing */
static void edge(char *line) {
    line[0] = '+';
    for (int x = 1; x <= WIDTH * 2; x++) line[x] = '-';
    line[WIDTH * 2 + 1] = '+';
    line[WIDTH * 2 + 2] = 0;
}
/* the well, and the falling piece if `falling` */
static void draw(const Game *g, int falling) {
    char line[WIDTH * 2 + 3];
    edge(line);
    printf("%s\n", line);
    for (int y = 0; y < HEIGHT; y++) {
        line[0] = '|';
        for (int x = 0; x < WIDTH; x++) {
            int row = y - g->y, col = x - g->x;
            int moving = falling && row >= 0 && row < 4 && col >= 0 && col < 4 && covers(g->piece, g->turn, row, col);
            char c = ' ';
            if (moving) c = '@';
            else if (g->cells[y * WIDTH + x] != 0) c = '#';
            line[x * 2 + 1] = c;
            line[x * 2 + 2] = c;
        }
        line[WIDTH * 2 + 1] = '|';
        printf("%s\n", line);
    }
    edge(line);
    printf("%s\n", line);
    printf("Score %d  Lines %d  Pieces %d\n", g->score, g->lines, g->pieces);
}

/* ---------------------------------------------------------------- the keyboard and the clock */
static int letter(int c) {
    if (c == 'a' || c == 'A' || c == 'h') return LEFT;
    if (c == 'd' || c == 'D' || c == 'l') return RIGHT;
    if (c == 'w' || c == 'W' || c == 'k') return TURN;
    if (c == 's' || c == 'S' || c == 'j') return DOWN;
    if (c == ' ') return DROP;
    if (c == 'q' || c == 'Q' || c == 27) return QUIT;
    return NONE;
}
#ifdef _WIN32
static void start_terminal(void) {
    HANDLE out = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode = 0;
    GetConsoleMode(out, &mode);
    SetConsoleMode(out, mode | 4);
}
static void stop_terminal(void) {}
static int read_key(void) {
    int key = NONE;
    while (_kbhit()) {
        int c = _getch();
        if (c == 0 || c == 224) {
            int code = _getch();
            if (code == 72) key = TURN;
            else if (code == 77) key = RIGHT;
            else if (code == 80) key = DOWN;
            else if (code == 75) key = LEFT;
        } else {
            key = letter(c);
        }
    }
    return key;
}
static void pause_ms(int ms) { Sleep(ms); }
#else
static void start_terminal(void) { system("stty -icanon -echo min 0 time 0"); }
static void stop_terminal(void) { system("stty sane"); }
static int read_key(void) {
    unsigned char bytes[16];
    int n = read(0, bytes, 16), key = NONE, i = 0;
    while (i < n) {
        if (bytes[i] == 27 && i + 2 < n && bytes[i + 1] == '[') {
            int code = bytes[i + 2];
            if (code == 'A') key = TURN;
            else if (code == 'C') key = RIGHT;
            else if (code == 'B') key = DOWN;
            else if (code == 'D') key = LEFT;
            i += 3;
        } else {
            key = letter(bytes[i]);
            i += 1;
        }
    }
    return key;
}
static void pause_ms(int ms) { usleep(ms * 1000); }
#endif

/* ---------------------------------------------------------------- the game */
int main(void) {
    Game g;
#ifdef DEMO
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        int shown = round == ROUNDS - 1;
        Random rng = random_new(DEMO_SEED);
        reset(&g);
        spawn(&g, &rng);
        while (g.over == 0 && g.pieces <= DEMO_PIECES) {
            choose(&g);
            fall(&g);
            land(&g);
            checksum = (checksum * 31 + g.score + g.lines * 7 + g.pieces) % 1000003;
            if (shown && g.pieces % DRAW_EVERY == 0) draw(&g, 0);
            spawn(&g, &rng);
        }
    }
    if (g.over) printf("The well is full after %d pieces\n", g.pieces);
    printf("Checksum %d\n", checksum);
#else
    Random rng = random_new((int)time(0));
    reset(&g);
    start_terminal();
    printf("\x1b[2J\x1b[?25l");
    spawn(&g, &rng);
    int tick = 0;
    while (g.over == 0) {
        int key = read_key();
        if (key == QUIT) break;
        if (key == LEFT && fits(&g, g.turn, g.x - 1, g.y)) g.x--;
        if (key == RIGHT && fits(&g, g.turn, g.x + 1, g.y)) g.x++;
        if (key == TURN && fits(&g, (g.turn + 1) % 4, g.x, g.y)) g.turn = (g.turn + 1) % 4;
        if (key == DROP) fall(&g);
        tick++;
        if (key == DOWN || key == DROP || tick % FALL_TICKS == 0) {
            if (fits(&g, g.turn, g.x, g.y + 1)) {
                g.y++;
            } else {
                land(&g);
                spawn(&g, &rng);
            }
        }
        printf("\x1b[H");
        draw(&g, 1);
        fflush(0);
        pause_ms(TICK_MS);
    }
    stop_terminal();
    printf("\x1b[?25h");
    printf("Game over: score %d, %d lines\n", g.score, g.lines);
#endif
    return 0;
}
