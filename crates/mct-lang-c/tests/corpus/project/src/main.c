/*
 * main.c - `kv`, a command line front end for the key-value store.
 *
 *   kv [-f journal] get <key>
 *   kv [-f journal] set <key> <value>
 *   kv [-f journal] del <key>
 *   kv [-f journal] pin <key>
 *   kv [-f journal] expire <key> <unix-seconds>
 *   kv [-f journal] list [prefix]
 *   kv [-f journal] dump
 *   kv [-f journal] compact
 *   kv [-f journal] stats
 */

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "kv.h"

#define DEFAULT_JOURNAL "kv.journal"
#define MAX_LISTED 4096
#define EXIT_USAGE 2

struct store {
    struct arena *arena;
    struct table *table;
    struct journal *journal;
    int verbose;
};

struct options {
    const char *journal_path;
    const char *command;
    char **args;
    int arg_count;
    int verbose;
};

typedef int (*command_fn)(struct store *store, char **args, int count);

struct command {
    const char *name;
    int min_args;
    int max_args;
    int writes;
    command_fn run;
    const char *help;
};

static void print_usage(FILE *out);

static void log_to_stderr(const char *message, long line)
{
    if (line > 0) {
        fprintf(stderr, "kv: journal line %ld: %s\n", line, message);
    } else {
        fprintf(stderr, "kv: %s\n", message);
    }
}

static uint64_t now_seconds(void)
{
    return (uint64_t)time(NULL);
}

static int store_open(struct store *store, const char *path, int read_only)
{
    memset(store, 0, sizeof(*store));
    store->arena = arena_create();
    if (store->arena == NULL) {
        return -1;
    }
    store->table = table_create(store->arena, 256);
    if (store->table == NULL) {
        arena_destroy(store->arena);
        return -1;
    }
    store->journal = journal_open(path, read_only);
    if (store->journal == NULL) {
        table_destroy(store->table);
        arena_destroy(store->arena);
        return -1;
    }
    if (journal_replay(store->journal, store->table, store->arena) != 0) {
        fprintf(stderr, "kv: %s\n", journal_error_name(journal_last_error()));
        return -1;
    }
    table_sweep(store->table, now_seconds());
    table_clear_dirty(store->table);
    return 0;
}

static void store_close(struct store *store)
{
    if (store->journal != NULL) {
        journal_sync(store->journal);
        journal_close(store->journal);
    }
    table_destroy(store->table);
    arena_destroy(store->arena);
}

static int record_op(struct store *store, enum op_kind kind, const char *key, const char *value, uint64_t at)
{
    struct op op = { kind, key, value, value != NULL ? strlen(value) : 0, at };
    if (journal_append(store->journal, &op) != 0) {
        fprintf(stderr, "kv: %s\n", journal_error_name(journal_last_error()));
        return 1;
    }
    return 0;
}

static int cmd_get(struct store *store, char **args, int count)
{
    (void)count;
    struct record *record = table_get(store->table, args[0]);
    if (record == NULL) {
        fprintf(stderr, "kv: no such key: %s\n", args[0]);
        return 1;
    }
    fwrite(record->value, 1, record->value_len, stdout);
    fputc('\n', stdout);
    return 0;
}

static int cmd_set(struct store *store, char **args, int count)
{
    (void)count;
    if (!key_is_valid(args[0])) {
        fprintf(stderr, "kv: invalid key: %s\n", args[0]);
        return EXIT_USAGE;
    }
    if (record_op(store, OP_SET, args[0], args[1], 0) != 0) {
        return 1;
    }
    return table_put(store->table, args[0], args[1], strlen(args[1])) != NULL ? 0 : 1;
}

static int cmd_del(struct store *store, char **args, int count)
{
    (void)count;
    int removed = table_delete(store->table, args[0]);
    if (removed < 0) {
        fprintf(stderr, "kv: %s is pinned\n", args[0]);
        return 1;
    }
    if (removed == 0) {
        return 0;
    }
    return record_op(store, OP_DEL, args[0], NULL, 0);
}

static int cmd_pin(struct store *store, char **args, int count)
{
    (void)count;
    if (!table_pin(store->table, args[0], 1)) {
        fprintf(stderr, "kv: no such key: %s\n", args[0]);
        return 1;
    }
    return record_op(store, OP_PIN, args[0], NULL, 0);
}

static int cmd_expire(struct store *store, char **args, int count)
{
    (void)count;
    uint64_t at = 0;
    if (!sv_parse_u64(sv_from(args[1]), &at)) {
        fprintf(stderr, "kv: not a timestamp: %s\n", args[1]);
        return EXIT_USAGE;
    }
    if (!table_expire(store->table, args[0], at)) {
        fprintf(stderr, "kv: no such key: %s\n", args[0]);
        return 1;
    }
    return record_op(store, OP_EXPIRE, args[0], NULL, at);
}

static int cmd_list(struct store *store, char **args, int count)
{
    const char *prefix = count > 0 ? args[0] : "";
    const struct record **sorted = malloc(sizeof(*sorted) * MAX_LISTED);
    if (sorted == NULL) {
        return 1;
    }
    size_t n = table_sorted(store->table, sorted, MAX_LISTED);
    for (size_t i = 0; i < n; i++) {
        if (sv_starts_with(sv_from(sorted[i]->key), prefix)) {
            puts(sorted[i]->key);
        }
    }
    free(sorted);
    return 0;
}

static int print_record(const struct record *record, void *context)
{
    buffer *line = context;
    line->len = 0;
    if (encode_record(line, record) != 0) {
        return 1;
    }
    fputs(line->data, stdout);
    return 0;
}

static int cmd_dump(struct store *store, char **args, int count)
{
    (void)args;
    (void)count;
    buffer line = { 0 };
    int rc = table_each(store->table, print_record, &line);
    buffer_free(&line);
    return rc;
}

static int cmd_compact(struct store *store, char **args, int count)
{
    (void)args;
    (void)count;
    if (journal_compact(store->journal, store->table) != 0) {
        fprintf(stderr, "kv: %s\n", journal_error_name(journal_last_error()));
        return 1;
    }
    return 0;
}

static int cmd_stats(struct store *store, char **args, int count)
{
    (void)args;
    (void)count;
    char memory[128];
    arena_describe(store->arena, memory, sizeof(memory));
    table_stats stats = table_stats_get();
    printf("keys:       %zu\n", table_count(store->table));
    printf("load:       %.2f\n", table_load(store->table));
    printf("memory:     %s\n", memory);
    printf("lookups:    %zu (%zu misses)\n", stats.lookups, stats.misses);
    printf("probes:     %zu (longest %zu)\n", stats.probes, stats.longest_probe);
    printf("replayed:   %llu\n", (unsigned long long)journal_replayed(store->journal));
    return 0;
}

static const struct command commands[] = {
    { "get", 1, 1, 0, cmd_get, "print the value of a key" },
    { "set", 2, 2, 1, cmd_set, "store a value under a key" },
    { "del", 1, 1, 1, cmd_del, "remove a key" },
    { "pin", 1, 1, 1, cmd_pin, "protect a key from deletion and expiry" },
    { "expire", 2, 2, 1, cmd_expire, "remove a key at a unix time" },
    { "list", 0, 1, 0, cmd_list, "list keys, optionally by prefix" },
    { "dump", 0, 0, 0, cmd_dump, "print every record in journal format" },
    { "compact", 0, 0, 1, cmd_compact, "rewrite the journal with live records only" },
    { "stats", 0, 0, 0, cmd_stats, "print table and memory statistics" },
};

static const struct command *find_command(const char *name)
{
    for (size_t i = 0; i < sizeof(commands) / sizeof(commands[0]); i++) {
        if (strcmp(commands[i].name, name) == 0) {
            return &commands[i];
        }
    }
    return NULL;
}

static void print_usage(FILE *out)
{
    fprintf(out, "usage: kv [-v] [-f journal] <command> [args]\n\ncommands:\n");
    for (size_t i = 0; i < sizeof(commands) / sizeof(commands[0]); i++) {
        fprintf(out, "  %-8s %s\n", commands[i].name, commands[i].help);
    }
}

static int parse_options(int argc, char **argv, struct options *opts)
{
    memset(opts, 0, sizeof(*opts));
    opts->journal_path = DEFAULT_JOURNAL;
    int i = 1;
    for (; i < argc && argv[i][0] == '-'; i++) {
        if (strcmp(argv[i], "-v") == 0) {
            opts->verbose = 1;
        } else if (strcmp(argv[i], "-f") == 0 && i + 1 < argc) {
            opts->journal_path = argv[++i];
        } else if (strcmp(argv[i], "-h") == 0) {
            print_usage(stdout);
            exit(0);
        } else {
            fprintf(stderr, "kv: unknown option %s\n", argv[i]);
            return -1;
        }
    }
    if (i >= argc) {
        return -1;
    }
    opts->command = argv[i];
    opts->args = argv + i + 1;
    opts->arg_count = argc - i - 1;
    return 0;
}

int main(int argc, char **argv)
{
    struct options opts;
    if (parse_options(argc, argv, &opts) != 0) {
        print_usage(stderr);
        return EXIT_USAGE;
    }
    const struct command *command = find_command(opts.command);
    if (command == NULL || opts.arg_count < command->min_args || opts.arg_count > command->max_args) {
        print_usage(stderr);
        return EXIT_USAGE;
    }
    if (opts.verbose) {
        journal_set_logger(log_to_stderr);
    }
    struct store store;
    if (store_open(&store, opts.journal_path, !command->writes) != 0) {
        return 1;
    }
    store.verbose = opts.verbose;
    int rc = command->run(&store, opts.args, opts.arg_count);
    store_close(&store);
    return rc;
}
