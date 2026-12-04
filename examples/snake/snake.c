/* Snake, in C: the same game as main.sf (and the other .sf files), to compare with it.
 *
 *   play:              gcc -o snake snake.c && ./snake
 *   watch a demo game: gcc -DDEMO -o snake snake.c && ./snake
 *
 * The demo must print exactly what the Surf version's does (tests/examples.rs checks it). */
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#ifdef _WIN32
#include <conio.h>
#include <windows.h>
#else
#include <unistd.h>
#endif

#define WIDTH 24
#define HEIGHT 12
#define MAX_LENGTH (WIDTH * HEIGHT)
#define START_LENGTH 4
#define FRAME_MS 120
#define BONUS_EVERY 3
#define BONUS_LIFE 25
#define DEMO_SEED 2024
#define DEMO_TURNS 600
#define DRAW_EVERY 50
#define UP 0
#define RIGHT 1
#define DOWN 2
#define LEFT 3
#define NONE -1
#define QUIT -2

/* ---------------------------------------------------------------- random numbers */
typedef struct { int state; } Random;
static Random random_new(int seed) { Random r = {seed % 65537}; return r; }
static int below(Random *r, int limit) {
    r->state = (r->state * 75 + 74) % 65537;
    return r->state % limit;
}

/* ---------------------------------------------------------------- items: food and bonuses */
typedef struct { int x, y, points, bonus, until; } Item;
static Item *item_new(int x, int y, int points) {
    Item *i = calloc(1, sizeof *i);
    i->x = x; i->y = y; i->points = points;
    return i;
}
static Item *bonus_new(int x, int y, int until) {
    Item *i = item_new(x, y, 5);
    i->bonus = 1; i->until = until;
    return i;
}
static char symbol(const Item *i) { return i->bonus ? '$' : '*'; }
static int gone(const Item *i, int turn) { return i->bonus && turn >= i->until; }

/* ---------------------------------------------------------------- the snake */
static const int DX[] = {0, 1, 0, -1};
static const int DY[] = {-1, 0, 1, 0};

typedef struct { int xs[MAX_LENGTH], ys[MAX_LENGTH], length, dir, growing; } Snake;
static Snake snake_new(int x, int y) {
    Snake s;
    s.length = START_LENGTH; s.dir = RIGHT; s.growing = 0;
    for (int i = 0; i < s.length; i++) { s.xs[i] = x - i; s.ys[i] = y; }
    return s;
}
static void turn_to(Snake *s, int to) { if ((to + 2) % 4 != s->dir) s->dir = to; }
static int next_x(const Snake *s) { return s->xs[0] + DX[s->dir]; }
static int next_y(const Snake *s) { return s->ys[0] + DY[s->dir]; }
static void step(Snake *s) {
    if (s->growing > 0 && s->length < MAX_LENGTH) { s->length++; s->growing--; }
    for (int i = s->length - 1; i > 0; i--) { s->xs[i] = s->xs[i - 1]; s->ys[i] = s->ys[i - 1]; }
    int x = next_x(s), y = next_y(s);
    s->xs[0] = x; s->ys[0] = y;
}
static int covers(const Snake *s, int x, int y) {
    for (int i = 0; i < s->length; i++) if (s->xs[i] == x && s->ys[i] == y) return 1;
    return 0;
}

/* ---------------------------------------------------------------- drawing */
static void edge(char *line) {
    line[0] = '+';
    for (int x = 1; x <= WIDTH; x++) line[x] = '-';
    line[WIDTH + 1] = '+';
    line[WIDTH + 2] = 0;
}
static void draw(const Snake *s, const Item *food, const Item *bonus, int score, int turn) {
    char cells[MAX_LENGTH], line[WIDTH + 3];
    for (int i = 0; i < MAX_LENGTH; i++) cells[i] = ' ';
    cells[food->y * WIDTH + food->x] = symbol(food);
    if (bonus) cells[bonus->y * WIDTH + bonus->x] = symbol(bonus);
    for (int i = 1; i < s->length; i++) cells[s->ys[i] * WIDTH + s->xs[i]] = 'o';
    cells[s->ys[0] * WIDTH + s->xs[0]] = '@';
    edge(line);
    printf("%s\n", line);
    for (int y = 0; y < HEIGHT; y++) {
        line[0] = '|';
        for (int x = 0; x < WIDTH; x++) line[x + 1] = cells[y * WIDTH + x];
        line[WIDTH + 1] = '|';
        printf("%s\n", line);
    }
    edge(line);
    printf("%s\n", line);
    printf("Score %d  Length %d  Turn %d\n", score, s->length, turn);
}

/* ---------------------------------------------------------------- the keyboard and the clock */
static int letter(int c) {
    if (c == 'w' || c == 'W' || c == 'k') return UP;
    if (c == 'd' || c == 'D' || c == 'l') return RIGHT;
    if (c == 's' || c == 'S' || c == 'j') return DOWN;
    if (c == 'a' || c == 'A' || c == 'h') return LEFT;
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
            if (code == 72) key = UP;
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
    int n = (int)read(0, bytes, 16), key = NONE, i = 0;
    while (i < n) {
        if (bytes[i] == 27 && i + 2 < n && bytes[i + 1] == '[') {
            int code = bytes[i + 2];
            if (code == 'A') key = UP;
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
static int free_cell(Random *rng, const Snake *s, const Item *a, const Item *b) {
    for (;;) {
        int x = below(rng, WIDTH);
        int y = below(rng, HEIGHT);
        int taken = covers(s, x, y) == 1 || (a && a->x == x && a->y == y) || (b && b->x == x && b->y == y);
        if (!taken) return y * WIDTH + x;
    }
}
static int safe(const Snake *s, int d) {
    int x = s->xs[0] + DX[d], y = s->ys[0] + DY[d];
    return x >= 0 && x < WIDTH && y >= 0 && y < HEIGHT && covers(s, x, y) == 0;
}
static int choose(const Snake *s, int tx, int ty) {
    int wants[7];
    wants[0] = tx > s->xs[0] ? RIGHT : (tx < s->xs[0] ? LEFT : NONE);
    wants[1] = ty > s->ys[0] ? DOWN : (ty < s->ys[0] ? UP : NONE);
    wants[2] = s->dir;
    wants[3] = UP; wants[4] = RIGHT; wants[5] = DOWN; wants[6] = LEFT;
    for (int i = 0; i < 7; i++) {
        int d = wants[i];
        if (d != NONE && (d + 2) % 4 != s->dir && safe(s, d)) return d;
    }
    return s->dir;
}

int main(void) {
#ifdef DEMO
    int live = 0;
    Random rng = random_new(DEMO_SEED);
#else
    int live = 1;
    Random rng = random_new((int)time(0));
#endif
    if (live) { start_terminal(); printf("\x1b[2J\x1b[?25l"); }
    Snake s = snake_new(WIDTH / 2, HEIGHT / 2);
    Item *food = 0, *bonus = 0;
    int at = free_cell(&rng, &s, food, bonus);
    food = item_new(at % WIDTH, at / WIDTH, 1);
    int score = 0, eaten = 0, turn = 0, over = 0;
    while (over == 0) {
#ifdef DEMO
        if (turn >= DEMO_TURNS) break;
        const Item *target = bonus ? bonus : food;
        turn_to(&s, choose(&s, target->x, target->y));
#else
        int key = read_key();
        if (key == QUIT) break;
        if (key != NONE) turn_to(&s, key);
#endif
        int x = next_x(&s), y = next_y(&s);
        if (x < 0 || x >= WIDTH || y < 0 || y >= HEIGHT || covers(&s, x, y) == 1) {
            over = 1;
        } else {
            step(&s);
            turn += 1;
            if (x == food->x && y == food->y) {
                score += food->points;
                s.growing += 1;
                eaten += 1;
                free(food);
                food = 0;
                at = free_cell(&rng, &s, food, bonus);
                food = item_new(at % WIDTH, at / WIDTH, 1);
                if (eaten % BONUS_EVERY == 0 && bonus == 0) {
                    at = free_cell(&rng, &s, food, bonus);
                    bonus = bonus_new(at % WIDTH, at / WIDTH, turn + BONUS_LIFE);
                }
            }
            if (bonus && x == bonus->x && y == bonus->y) {
                score += bonus->points;
                s.growing += 2;
                free(bonus);
                bonus = 0;
            } else if (bonus && gone(bonus, turn) == 1) {
                free(bonus);
                bonus = 0;
            }
        }
#ifdef DEMO
        if (turn % DRAW_EVERY == 0 || over == 1) draw(&s, food, bonus, score, turn);
#else
        printf("\x1b[H");
        draw(&s, food, bonus, score, turn);
        fflush(0);
        pause_ms(FRAME_MS);
#endif
    }
    if (over == 1) printf("Game over! Score %d, length %d\n", score, s.length);
    else printf("Done. Score %d, length %d\n", score, s.length);
    free(food);
    if (bonus) free(bonus);
    if (live) { printf("\x1b[?25h"); stop_terminal(); }
    return 0;
}
