#include <stdio.h>
#include <stdlib.h>
#include "config.h"

/* Macros: an object-like constant and a function-like macro. */
#define MAX_ITEMS 16
#define SQUARE(x) ((x) * (x))

/* Globals: a variable, a constant and a file-local static. */
int item_count = 0;
const double ratio = 0.5;
static char buffer[64];

/* Types: a struct (C's class), a union, an enum and typedefs. */
struct point {
    int x;
    int y;
};

typedef struct {
    struct point origin;
    unsigned width;
    unsigned height;
    void (*draw)(const struct point *at);
} rect_t;

union number {
    int as_int;
    float as_float;
};

enum color { RED, GREEN = 2, BLUE };

typedef unsigned long size_type;

/* A prototype, then functions with and without parameters and with and
 * without a return value. */
static int area(const rect_t *r);

void reset(void) {
    item_count = 0;
}

void log_point(const struct point *p, const char *label) {
    printf("%s: %d,%d\n", label, p->x, p->y);
}

int next_id(void) {
    return ++item_count;
}

static int area(const rect_t *r) {
    int w = (int)r->width;
    return w * (int)r->height;
}

char *copy_name(const char *name, size_t len, ...) {
    char *out = malloc(len + 1);
    for (size_t i = 0; i < len; i++) {
        out[i] = name[i];
    }
    out[len] = '\0';
    return out;
}

int main(int argc, char **argv) {
    rect_t r = { { 0, 0 }, 2, 3, NULL };
    int total = area(&r) + SQUARE(argc);
    log_point(&r.origin, argv[0]);
    reset();
    return total > MAX_ITEMS ? next_id() : 0;
}
