#include <stdio.h>

/* Account (C++ style) */
typedef struct { int balance, history; } Account;
static Account account_new(int start) { Account a = {start, 0}; return a; }
static void account_record(Account *a) { a->history++; }
static void account_deposit(Account *a, int n) { a->balance += n; account_record(a); }
static void account_withdraw(Account *a, int n) {
    if (n > a->balance) n = a->balance;
    a->balance -= n;
    account_record(a);
}
static int account_fee(void) { return 2; }
static int account_after_fees(const Account *a) { return a->balance - account_fee() * a->history; }

/* Counter (Java style) */
typedef struct { int count, step; } Counter;
static void counter_tick(Counter *c) { c->count += c->step; }

/* Temperature (TypeScript style) */
typedef struct { double celsius; } Temperature;
static double fahrenheit(const Temperature *t) { return t->celsius * 9 / 5 + 32; }

/* Rect (Python style): w holds floats, h ints */
typedef struct { double w; int h; const char *label; } Rect;
static Rect rect_new(double w, int h) { Rect r = {w, h, "rect"}; return r; }
static double rect_area(const Rect *r) { return r->w * r->h; }
static Rect rect_scaled(const Rect *r, int k) { return rect_new(r->w * k, r->h * k); }

/* Stack (Rust style) */
typedef struct { int top; int items[4]; } Stack;
static void stack_push(Stack *s, int x) { s->items[s->top] = x; s->top += 1; }
static int stack_pop(Stack *s) { s->top -= 1; return s->items[s->top]; }
static int stack_peek(const Stack *s) { return s->items[s->top - 1]; }

static double half(int x) { return x / 2.0; }
static int twice(int x) { return x * 2; }

/* whole floats are shown with ".0", as Sulfur shows them */
static void show_float(double x) {
    if (x == (long long)x) printf("%lld.0", (long long)x); else printf("%g", x);
}

int main(void) {
    Account a = account_new(100);
    account_deposit(&a, 50);
    account_withdraw(&a, 500);
    account_deposit(&a, 7);
    printf("%d %d %d %d\n", a.balance, a.history, account_after_fees(&a), account_fee());

    Counter c = {0, 3};
    counter_tick(&c);
    counter_tick(&c);
    printf("%d\n", c.count);
    c.count = 40;
    counter_tick(&c);
    printf("%d\n", c.count);

    Temperature t = {100.0};
    show_float(fahrenheit(&t)); printf("\n");
    t.celsius += -40;
    show_float(fahrenheit(&t)); printf("\n");

    Rect r = rect_new(2, 3);
    Rect big = rect_scaled(&r, 10);
    show_float(rect_area(&r)); printf(" "); show_float(rect_area(&big)); printf(" %s\n", big.label);
    Rect f = rect_new(1.5, 2);
    show_float(rect_area(&f)); printf(" Rect { w: "); show_float(f.w); printf(", h: %d, label: \"%s\" }\n", f.h, f.label);

    Stack s = {0, {0}};
    stack_push(&s, 5);
    stack_push(&s, 8);
    stack_push(&s, 13);
    int popped = stack_pop(&s);
    printf("%d %d %d\n", popped, stack_peek(&s), s.top);

    show_float(half(7)); printf(" %d\n", twice(21));
    return 0;
}
