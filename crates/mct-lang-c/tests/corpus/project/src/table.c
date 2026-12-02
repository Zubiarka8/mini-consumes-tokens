/*
 * table.c - open-addressing hash table from string keys to records.
 *
 * Keys and values live in the store's arena (arena.c); the table only
 * holds slots. Deleted slots become tombstones so probing still finds the
 * keys stored after them; the table is rebuilt when tombstones pile up.
 */

#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "kv.h"

#define TABLE_MIN_CAPACITY 16
#define TABLE_MAX_LOAD_PERCENT 70
#define TABLE_TOMBSTONE ((struct record *)(uintptr_t)1)
#define FNV_OFFSET 1469598103934665603ULL
#define FNV_PRIME 1099511628211ULL

struct record {
    const char *key;
    const char *value;
    size_t value_len;
    uint64_t version;
    uint64_t expires_at;
    unsigned flags;
};

enum record_flags {
    RECORD_PINNED = 1u << 0,
    RECORD_DIRTY = 1u << 1,
    RECORD_BINARY = 1u << 2
};

struct table {
    struct record **slots;
    size_t capacity;
    size_t count;
    size_t tombstones;
    uint64_t next_version;
    struct arena *arena;
};

typedef int (*record_visitor)(const struct record *record, void *context);

typedef struct {
    size_t probes;
    size_t longest_probe;
    size_t lookups;
    size_t misses;
} table_stats;

static table_stats stats;

uint64_t hash_bytes(const void *data, size_t len)
{
    const unsigned char *bytes = data;
    uint64_t hash = FNV_OFFSET;
    for (size_t i = 0; i < len; i++) {
        hash ^= bytes[i];
        hash *= FNV_PRIME;
    }
    return hash;
}

uint64_t hash_string(const char *text)
{
    return hash_bytes(text, strlen(text));
}

static size_t round_capacity(size_t wanted)
{
    size_t capacity = TABLE_MIN_CAPACITY;
    while (capacity < wanted) {
        capacity <<= 1;
    }
    return capacity;
}

static int slot_is_live(const struct record *slot)
{
    return slot != NULL && slot != TABLE_TOMBSTONE;
}

struct table *table_create(struct arena *arena, size_t expected)
{
    struct table *t = calloc(1, sizeof(struct table));
    if (t == NULL) {
        return NULL;
    }
    t->capacity = round_capacity(expected * 100 / TABLE_MAX_LOAD_PERCENT + 1);
    t->slots = calloc(t->capacity, sizeof(struct record *));
    if (t->slots == NULL) {
        free(t);
        return NULL;
    }
    t->arena = arena;
    t->next_version = 1;
    return t;
}

void table_destroy(struct table *t)
{
    if (t == NULL) {
        return;
    }
    free(t->slots);
    free(t);
}

static size_t probe_index(const struct table *t, const char *key, int *found)
{
    size_t mask = t->capacity - 1;
    size_t index = (size_t)hash_string(key) & mask;
    size_t first_tombstone = SIZE_MAX;
    size_t steps = 0;
    for (;;) {
        struct record *slot = t->slots[index];
        steps++;
        if (slot == NULL) {
            *found = 0;
            break;
        }
        if (slot == TABLE_TOMBSTONE) {
            if (first_tombstone == SIZE_MAX) {
                first_tombstone = index;
            }
        } else if (strcmp(slot->key, key) == 0) {
            *found = 1;
            break;
        }
        index = (index + 1) & mask;
    }
    stats.probes += steps;
    if (steps > stats.longest_probe) {
        stats.longest_probe = steps;
    }
    if (!*found && first_tombstone != SIZE_MAX) {
        return first_tombstone;
    }
    return index;
}

static int table_rehash(struct table *t, size_t capacity)
{
    struct record **old = t->slots;
    size_t old_capacity = t->capacity;
    struct record **slots = calloc(capacity, sizeof(struct record *));
    if (slots == NULL) {
        return -1;
    }
    t->slots = slots;
    t->capacity = capacity;
    t->count = 0;
    t->tombstones = 0;
    for (size_t i = 0; i < old_capacity; i++) {
        if (slot_is_live(old[i])) {
            int found = 0;
            size_t index = probe_index(t, old[i]->key, &found);
            t->slots[index] = old[i];
            t->count++;
        }
    }
    free(old);
    return 0;
}

static int table_reserve(struct table *t)
{
    size_t used = t->count + t->tombstones + 1;
    if (used * 100 <= t->capacity * TABLE_MAX_LOAD_PERCENT) {
        return 0;
    }
    size_t capacity = t->count * 2 > t->capacity ? t->capacity * 2 : t->capacity;
    return table_rehash(t, capacity);
}

struct record *table_get(struct table *t, const char *key)
{
    int found = 0;
    size_t index = probe_index(t, key, &found);
    stats.lookups++;
    if (!found) {
        stats.misses++;
        return NULL;
    }
    return t->slots[index];
}

struct record *table_put(struct table *t, const char *key, const char *value, size_t len)
{
    if (table_reserve(t) != 0) {
        return NULL;
    }
    int found = 0;
    size_t index = probe_index(t, key, &found);
    struct record *record = found ? t->slots[index] : NULL;
    if (record == NULL) {
        record = arena_zalloc(t->arena, sizeof(struct record));
        if (record == NULL) {
            return NULL;
        }
        record->key = arena_strdup(t->arena, key);
        if (t->slots[index] == TABLE_TOMBSTONE) {
            t->tombstones--;
        }
        t->slots[index] = record;
        t->count++;
    }
    record->value = arena_copy(t->arena, value, len);
    record->value_len = len;
    record->version = t->next_version++;
    record->flags |= RECORD_DIRTY;
    if (memchr(value, '\0', len) != NULL) {
        record->flags |= RECORD_BINARY;
    }
    return record;
}

int table_delete(struct table *t, const char *key)
{
    int found = 0;
    size_t index = probe_index(t, key, &found);
    if (!found) {
        return 0;
    }
    if (t->slots[index]->flags & RECORD_PINNED) {
        return -1;
    }
    t->slots[index] = TABLE_TOMBSTONE;
    t->count--;
    t->tombstones++;
    if (t->tombstones > t->capacity / 4) {
        table_rehash(t, t->capacity);
    }
    return 1;
}

int table_pin(struct table *t, const char *key, int pinned)
{
    struct record *record = table_get(t, key);
    if (record == NULL) {
        return 0;
    }
    if (pinned) {
        record->flags |= RECORD_PINNED;
    } else {
        record->flags &= ~RECORD_PINNED;
    }
    return 1;
}

int table_expire(struct table *t, const char *key, uint64_t at)
{
    struct record *record = table_get(t, key);
    if (record == NULL) {
        return 0;
    }
    record->expires_at = at;
    return 1;
}

size_t table_sweep(struct table *t, uint64_t now)
{
    size_t removed = 0;
    for (size_t i = 0; i < t->capacity; i++) {
        struct record *record = t->slots[i];
        if (!slot_is_live(record) || record->expires_at == 0) {
            continue;
        }
        if (record->expires_at <= now && !(record->flags & RECORD_PINNED)) {
            t->slots[i] = TABLE_TOMBSTONE;
            t->count--;
            t->tombstones++;
            removed++;
        }
    }
    return removed;
}

int table_each(const struct table *t, record_visitor visit, void *context)
{
    for (size_t i = 0; i < t->capacity; i++) {
        if (slot_is_live(t->slots[i])) {
            int rc = visit(t->slots[i], context);
            if (rc != 0) {
                return rc;
            }
        }
    }
    return 0;
}

static int compare_keys(const void *left, const void *right)
{
    const struct record *const *a = left;
    const struct record *const *b = right;
    return strcmp((*a)->key, (*b)->key);
}

size_t table_sorted(const struct table *t, const struct record **out, size_t cap)
{
    size_t n = 0;
    for (size_t i = 0; i < t->capacity && n < cap; i++) {
        if (slot_is_live(t->slots[i])) {
            out[n++] = t->slots[i];
        }
    }
    qsort(out, n, sizeof(*out), compare_keys);
    return n;
}

size_t table_count(const struct table *t)
{
    return t->count;
}

void table_clear_dirty(struct table *t)
{
    for (size_t i = 0; i < t->capacity; i++) {
        if (slot_is_live(t->slots[i])) {
            t->slots[i]->flags &= ~RECORD_DIRTY;
        }
    }
}

double table_load(const struct table *t)
{
    return t->capacity == 0 ? 0.0 : (double)t->count / (double)t->capacity;
}

void table_stats_reset(void)
{
    memset(&stats, 0, sizeof(stats));
}

table_stats table_stats_get(void)
{
    return stats;
}
