#include <stdio.h>

typedef struct { int x; } used_point;
typedef struct { int y; } unused_point;
typedef int (*callback_t)(int);

int used_helper(int n) { return n + 1; }

static int same_file_helper(int n) { return n * 2; }

int doubled(int n) { return same_file_helper(n); }

static int unused_static(void) { return 0; }

int unused_public(void) { return 1; }

int on_event(int code) { return code; }

callback_t handler = on_event;

int read_point(used_point p) { return p.x; }
