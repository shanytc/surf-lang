/* Math: C's math functions at work, the same program as math.sf, to compare the two in size and
 * speed: numbers drawn from the normal distribution, and how likely each is (log, sqrt, cos,
 * exp); ways between cities, on a round Earth and on a flat map (sin, cos, asin, atan2, tan,
 * asinh, hypot, acos); savings that grow, and how long until they double (pow, log1p, expm1,
 * log2, exp2, log10); a wave's strongest notes (sin, cos); a small neural network's answers
 * (tanh, exp); and hanging chains and their like (cosh, sinh, acosh, atanh, atan, cbrt).
 *
 *   run it:            gcc -o math math.c -lm && ./math
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what math.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller): sums to a few digits, where C's libraries agree. */
#include <math.h>
#include <stdio.h>

#ifdef DEMO
#define DRAWS 400
#define CITIES 12
#define YEARS 40
#define SAMPLES 64
#define INPUTS 100
#else
#define DRAWS 60000
#define CITIES 180
#define YEARS 6000
#define SAMPLES 512
#define INPUTS 12000
#endif
#define NOTES 24
#ifndef ROUNDS
#define ROUNDS 1
#endif

static const double PI = 3.141592653589793;
static unsigned seed = 2024;

/* a number from 0 to 1, neither of them */
static double uniform(void) {
    seed = seed * 1664525u + 1013904223u;
    return ((seed >> 8) + 0.5) / 16777216.0;
}

/* a checksum of a float: its value in millionths, rounded, the last six digits */
static int millionths(double x) {
    double m = floor(x * 1e6 + 0.5);
    return (int)(m - floor(m / 1e6) * 1e6);
}

/* numbers drawn from the normal distribution, their mean and spread, and how likely they are */
static int normal(int show) {
    double sum = 0.0, squares = 0.0, likely = 0.0;
    for (int i = 0; i < DRAWS; i++) {
        double u = uniform(), v = uniform();
        double x = sqrt(-2.0 * log(u)) * cos(2.0 * PI * v);
        sum += x;
        squares += x * x;
        likely += exp(-0.5 * x * x);
    }
    double mean = sum / DRAWS;
    double spread = sqrt(squares / DRAWS - mean * mean);
    double density = likely / DRAWS / sqrt(2.0 * PI);
    if (show) printf("Normal: mean %.6f, spread %.6f, density %.6f\n", mean, spread, density);
    return millionths(mean) ^ millionths(spread) ^ millionths(density);
}

static double latitude[CITIES], longitude[CITIES];

/* the ways between every two of some cities: on the Earth, and on Mercator's map of it */
static int cities(int show) {
    for (int i = 0; i < CITIES; i++) {
        latitude[i] = asin(uniform() * 1.8 - 0.9);
        longitude[i] = (uniform() * 2.0 - 1.0) * PI;
    }
    double earth = 0.0, turns = 0.0, map = 0.0, farthest = 0.0;
    for (int i = 0; i < CITIES; i++) {
        for (int j = 0; j < i; j++) {
            double a = sin((latitude[i] - latitude[j]) / 2.0), b = sin((longitude[i] - longitude[j]) / 2.0);
            double c = cos(latitude[i]), d = cos(latitude[j]);
            double way = 2.0 * asin(sqrt(a * a + c * d * b * b));
            earth += way;
            if (way > farthest) farthest = way;
            turns += fabs(atan2(sin(longitude[i] - longitude[j]) * c, d * sin(latitude[i]) - sin(latitude[j]) * c * cos(longitude[i] - longitude[j])));
            map += hypot(longitude[i] - longitude[j], asinh(tan(latitude[i])) - asinh(tan(latitude[j])));
        }
    }
    double pairs = CITIES * (CITIES - 1) / 2;
    double corner = acos(cos(farthest) / 1.5);
    if (show) printf("Cities: %.3f km apart, %.6f to turn, %.6f on the map, corner %.6f\n", earth / pairs * 6371.0, turns / pairs, map / pairs, corner);
    return millionths(earth / pairs) ^ millionths(turns / pairs) ^ millionths(map / pairs) ^ millionths(corner);
}

/* savings at many rates: what they come to, and how long until they double */
static int savings(int show) {
    double total = 0.0, doubled = 0.0, digits = 0.0, halves = 0.0;
    for (int i = 1; i <= YEARS; i++) {
        double rate = 0.1 * i / YEARS, years = 1.0 + i % 40;
        total += pow(1.0 + rate, years);
        double continuous = expm1(rate * years);
        doubled += log(2.0) / log1p(rate);
        digits += log10(1000.0 * (1.0 + continuous));
        halves += exp2(-years / 8.0) * log2(3.0 + continuous);
    }
    if (show) printf("Savings: %.6f times, doubled in %.6f years, %.6f digits, %.6f left\n", total / YEARS, doubled / YEARS, digits / YEARS, halves / YEARS);
    return millionths(total / YEARS) ^ millionths(doubled / YEARS) ^ millionths(digits / YEARS) ^ millionths(halves / YEARS);
}

static double wave[SAMPLES];

/* how loud each note is in a wave of three */
static int notes(int show) {
    for (int i = 0; i < SAMPLES; i++) {
        double t = 2.0 * PI * i / SAMPLES;
        wave[i] = sin(3.0 * t) + 0.5 * cos(7.0 * t) + 0.25 * sin(11.0 * t + 1.0);
    }
    int found = 0, sum = 0;
    for (int note = 0; note < NOTES; note++) {
        double re = 0.0, im = 0.0;
        for (int i = 0; i < SAMPLES; i++) {
            double t = 2.0 * PI * note * i / SAMPLES;
            re += wave[i] * cos(t);
            im -= wave[i] * sin(t);
        }
        double loud = sqrt(re * re + im * im) * 2.0 / SAMPLES;
        sum ^= millionths(loud);
        if (loud > 0.1) {
            if (show) printf("Note %d: %.6f\n", note, loud);
            found++;
        }
    }
    return sum ^ found;
}

static double weight[4][4], out[5];

/* a network of three inputs, four cells and one answer, from 0 to 1 */
static int network(int show) {
    for (int i = 0; i < 4; i++) {
        for (int j = 0; j < 4; j++) weight[i][j] = uniform() * 4.0 - 2.0;
    }
    for (int i = 0; i < 5; i++) out[i] = uniform() * 4.0 - 2.0;
    double sum = 0.0, squares = 0.0;
    for (int n = 0; n < INPUTS; n++) {
        double a = uniform(), b = uniform(), c = uniform();
        double answer = out[4];
        for (int i = 0; i < 4; i++) {
            answer += out[i] * tanh(weight[i][0] * a + weight[i][1] * b + weight[i][2] * c + weight[i][3]);
        }
        answer = 1.0 / (1.0 + exp(-answer));
        sum += answer;
        squares += answer * answer;
    }
    double mean = sum / INPUTS;
    double spread = sqrt(squares / INPUTS - mean * mean);
    if (show) printf("Network: mean %.6f, spread %.6f\n", mean, spread);
    return millionths(mean) ^ millionths(spread);
}

/* chains hung from two poles: their lengths and slopes, and the way back from each */
static int chains(int show) {
    double length = 0.0, slope = 0.0, back = 0.0, side = 0.0;
    for (int i = 1; i <= INPUTS; i++) {
        double x = 3.0 * i / INPUTS;
        double height = cosh(x), along = sinh(x);
        length += along;
        slope += atan(along);
        back += acosh(height) + atanh(along / height * 0.99);
        side += cbrt(height * along);
    }
    if (show) printf("Chains: %.6f long, slope %.6f, back %.6f, side %.6f\n", length / INPUTS, slope / INPUTS, back / INPUTS, side / INPUTS);
    return millionths(length / INPUTS) ^ millionths(slope / INPUTS) ^ millionths(back / INPUTS) ^ millionths(side / INPUTS);
}

int main(void) {
    int sum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        int show = round == 0;
        seed = 2024;
        sum = normal(show);
        sum ^= cities(show);
        sum ^= savings(show);
        sum ^= notes(show);
        sum ^= network(show);
        sum ^= chains(show);
    }
    printf("Checksum %d\n", sum);
    return 0;
}
