/*
 * arena.c - bump allocator and owned strings for the key-value store.
 *
 * Every record, key and value that the store keeps alive is carved out of
 * an arena. An arena is a linked list of blocks; allocation bumps a cursor
 * inside the current block and starts a new block when the request does not
 * fit. Nothing is freed individually: the whole arena is reset or released.
 */

#include <stddef.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "kv.h"

#define ARENA_MIN_BLOCK 4096
#define ARENA_ALIGN 16
#define ALIGN_UP(n, a) (((n) + ((a) - 1)) & ~((size_t)(a) - 1))

typedef struct arena_block {
    struct arena_block *next;
    size_t capacity;
    size_t used;
    unsigned char data[];
} arena_block;

struct arena {
    arena_block *head;
    size_t total_bytes;
    size_t block_count;
    size_t peak_bytes;
};

typedef struct {
    const char *ptr;
    size_t len;
} str_view;

enum arena_status {
    ARENA_OK = 0,
    ARENA_NO_MEMORY,
    ARENA_TOO_LARGE
};

static size_t arena_limit = (size_t)64 * 1024 * 1024;

static arena_block *block_new(size_t capacity)
{
    arena_block *block = malloc(sizeof(arena_block) + capacity);
    if (block == NULL) {
        return NULL;
    }
    block->next = NULL;
    block->capacity = capacity;
    block->used = 0;
    return block;
}

static size_t block_size_for(size_t request)
{
    size_t size = ARENA_MIN_BLOCK;
    while (size < request) {
        size *= 2;
    }
    return size;
}

struct arena *arena_create(void)
{
    struct arena *a = calloc(1, sizeof(struct arena));
    if (a == NULL) {
        return NULL;
    }
    a->head = block_new(ARENA_MIN_BLOCK);
    if (a->head == NULL) {
        free(a);
        return NULL;
    }
    a->block_count = 1;
    return a;
}

void arena_set_limit(size_t bytes)
{
    arena_limit = bytes;
}

size_t arena_get_limit(void)
{
    return arena_limit;
}

static enum arena_status arena_grow(struct arena *a, size_t request)
{
    size_t size = block_size_for(request);
    if (a->total_bytes + size > arena_limit) {
        return ARENA_TOO_LARGE;
    }
    arena_block *block = block_new(size);
    if (block == NULL) {
        return ARENA_NO_MEMORY;
    }
    block->next = a->head;
    a->head = block;
    a->block_count += 1;
    return ARENA_OK;
}

void *arena_alloc(struct arena *a, size_t size)
{
    size_t aligned = ALIGN_UP(size, ARENA_ALIGN);
    arena_block *block = a->head;
    if (block == NULL || block->capacity - block->used < aligned) {
        if (arena_grow(a, aligned) != ARENA_OK) {
            return NULL;
        }
        block = a->head;
    }
    void *out = block->data + block->used;
    block->used += aligned;
    a->total_bytes += aligned;
    if (a->total_bytes > a->peak_bytes) {
        a->peak_bytes = a->total_bytes;
    }
    return out;
}

void *arena_zalloc(struct arena *a, size_t size)
{
    void *out = arena_alloc(a, size);
    if (out != NULL) {
        memset(out, 0, size);
    }
    return out;
}

void *arena_copy(struct arena *a, const void *src, size_t size)
{
    void *out = arena_alloc(a, size);
    if (out != NULL && size > 0) {
        memcpy(out, src, size);
    }
    return out;
}

char *arena_strndup(struct arena *a, const char *src, size_t len)
{
    char *out = arena_alloc(a, len + 1);
    if (out == NULL) {
        return NULL;
    }
    memcpy(out, src, len);
    out[len] = '\0';
    return out;
}

char *arena_strdup(struct arena *a, const char *src)
{
    return arena_strndup(a, src, strlen(src));
}

char *arena_concat(struct arena *a, const char *left, const char *right)
{
    size_t l = strlen(left);
    size_t r = strlen(right);
    char *out = arena_alloc(a, l + r + 1);
    if (out == NULL) {
        return NULL;
    }
    memcpy(out, left, l);
    memcpy(out + l, right, r);
    out[l + r] = '\0';
    return out;
}

void arena_reset(struct arena *a)
{
    arena_block *block = a->head;
    while (block != NULL && block->next != NULL) {
        arena_block *next = block->next;
        free(block);
        block = next;
    }
    if (block != NULL) {
        block->used = 0;
    }
    a->head = block;
    a->total_bytes = 0;
    a->block_count = block != NULL ? 1 : 0;
}

void arena_destroy(struct arena *a)
{
    if (a == NULL) {
        return;
    }
    arena_block *block = a->head;
    while (block != NULL) {
        arena_block *next = block->next;
        free(block);
        block = next;
    }
    free(a);
}

size_t arena_used(const struct arena *a)
{
    return a->total_bytes;
}

size_t arena_peak(const struct arena *a)
{
    return a->peak_bytes;
}

size_t arena_blocks(const struct arena *a)
{
    return a->block_count;
}

/* String views never own memory; they point into an arena or a literal. */

str_view sv_from(const char *text)
{
    str_view view = { text, text != NULL ? strlen(text) : 0 };
    return view;
}

str_view sv_slice(str_view view, size_t start, size_t len)
{
    if (start > view.len) {
        start = view.len;
    }
    if (len > view.len - start) {
        len = view.len - start;
    }
    str_view out = { view.ptr + start, len };
    return out;
}

int sv_equal(str_view a, str_view b)
{
    return a.len == b.len && (a.len == 0 || memcmp(a.ptr, b.ptr, a.len) == 0);
}

int sv_starts_with(str_view view, const char *prefix)
{
    size_t n = strlen(prefix);
    return view.len >= n && memcmp(view.ptr, prefix, n) == 0;
}

static int is_space(char c)
{
    return c == ' ' || c == '\t' || c == '\r' || c == '\n';
}

str_view sv_trim(str_view view)
{
    size_t start = 0;
    size_t end = view.len;
    while (start < end && is_space(view.ptr[start])) {
        start++;
    }
    while (end > start && is_space(view.ptr[end - 1])) {
        end--;
    }
    return sv_slice(view, start, end - start);
}

long sv_find(str_view view, char needle)
{
    for (size_t i = 0; i < view.len; i++) {
        if (view.ptr[i] == needle) {
            return (long)i;
        }
    }
    return -1;
}

int sv_split_once(str_view view, char sep, str_view *left, str_view *right)
{
    long at = sv_find(view, sep);
    if (at < 0) {
        return 0;
    }
    *left = sv_slice(view, 0, (size_t)at);
    *right = sv_slice(view, (size_t)at + 1, view.len - (size_t)at - 1);
    return 1;
}

char *sv_to_cstr(struct arena *a, str_view view)
{
    return arena_strndup(a, view.ptr, view.len);
}

int sv_parse_u64(str_view view, uint64_t *out)
{
    uint64_t value = 0;
    if (view.len == 0) {
        return 0;
    }
    for (size_t i = 0; i < view.len; i++) {
        char c = view.ptr[i];
        if (c < '0' || c > '9') {
            return 0;
        }
        uint64_t digit = (uint64_t)(c - '0');
        if (value > (UINT64_MAX - digit) / 10) {
            return 0;
        }
        value = value * 10 + digit;
    }
    *out = value;
    return 1;
}

/* Diagnostics for `kv stats`. */

const char *arena_status_name(enum arena_status status)
{
    switch (status) {
    case ARENA_OK:
        return "ok";
    case ARENA_NO_MEMORY:
        return "out of memory";
    case ARENA_TOO_LARGE:
        return "arena limit reached";
    }
    return "unknown";
}

void arena_describe(const struct arena *a, char *buf, size_t cap)
{
    if (cap == 0) {
        return;
    }
    size_t used = arena_used(a);
    size_t peak = arena_peak(a);
    size_t blocks = arena_blocks(a);
    int written = 0;
    written = snprintf(buf, cap, "%zu bytes in %zu blocks (peak %zu)", used, blocks, peak);
    if (written < 0) {
        buf[0] = '\0';
    }
}
