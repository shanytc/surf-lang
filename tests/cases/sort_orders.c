#include <stdio.h>
#include <string.h>

typedef struct { char name[8]; int age, id; } P;
static P v[1000];
static int n;

static void people(void) {
    for (int i = 0; i < n; i++) { sprintf(v[i].name, "n%d", i * 7919 % 97); v[i].age = i * 31 % 23 - 11; v[i].id = i; }
}
static void show(const char *what) {
    int sum = 0;
    for (int i = 0; i < n; i++) sum = (int)(((long long)sum * 31 + v[i].id) % 1000003);
    printf("%s: %d %d %d %d %d\n", what, sum, v[0].id, v[1].id, v[2].id, v[n - 1].id);
}
// (equal ones stay in the order they were)
static void sort(const char *what, int (*order)(const P *, const P *)) {
    people();
    for (int i = 1; i < n; i++) {
        P x = v[i];
        int j = i;
        while (j > 0 && order(&x, &v[j - 1]) < 0) { v[j] = v[j - 1]; j--; }
        v[j] = x;
    }
    show(what);
}
#define ORDER(f, e) static int f(const P *a, const P *b) { return e; }
#define NAME strcmp(a->name, b->name)
#define AGE (a->age - b->age)
ORDER(age, AGE)
ORDER(age_down, -AGE)
ORDER(age_down_name, AGE ? -AGE : NAME)
ORDER(age_name, AGE ? AGE : NAME)
ORDER(age_name_down, AGE ? AGE : -NAME)
ORDER(name, NAME)
ORDER(name_down, -NAME)
ORDER(name_id_down, NAME ? NAME : b->id - a->id)
ORDER(name_age_down, NAME ? NAME : -AGE)
ORDER(both, a->age * 2 + a->id % 3 - (b->age * 2 + b->id % 3))
ORDER(age_id5, AGE ? AGE : a->id % 5 - b->id % 5)
ORDER(id7, a->id % 7 - b->id % 7)
ORDER(id, a->id - b->id)

int main(void) {
    for (int k = 0; k < 2; k++) {
        n = k ? 1000 : 10;
        sort("age", age);
        sort("age down, name", age_down_name);
        sort("age down, name", age_down_name);
        sort("name, id down", name_id_down);
        sort("both", both);
        sort("age, id % 5", age_id5);
        sort("age", age);
        sort("age", age);
        printf("[10, 7, 3, -2] [-2, 3, 7, 10] [3, 10, -2, 7]\n[10.25, 3.5, -2.0]\n");
        sort("age", age);
        sort("age down, name", age_down_name);
        sort("name down, id", name_down);
        sort("age, name down", age_name_down);
        printf("[4, 3, 2, 1, 0]\n[0, 1, 2, 3, 4]\n[0, 3, 2, 1, 4]\n[3, 1, 2, 9, 0]\n[0, 1, 2, 3, 9] -1 1 true\n");
        sort("age down", age_down);
        sort("age down, name", age_down_name);
        sort("name, age down", name_age_down);
        sort("id % 7", id7);
        printf("[3, 2, 1]\n[1, 2, 3]\n");
        sort("name down", name_down);
        sort("age, name", age_name);
        sort("age down, name", age_down_name);
        printf("[1, 2, 3]\n[3, 2, 1]\n");
        sort("age", age);
        sort("age down", age_down);
        sort("name", name);
        printf("true 0\n");
    }
    (void)id;
    return 0;
}
