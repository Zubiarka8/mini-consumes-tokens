/*
 * journal.c - append-only write-ahead log for the key-value store.
 *
 * Every change is encoded by codec.c and appended to the journal before it
 * is applied to the table. On start the journal is replayed; `kv compact`
 * rewrites it as one SET per live record and swaps it in atomically.
 */

#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "kv.h"

#define JOURNAL_MAGIC "KVJ1"
#define JOURNAL_SYNC_EVERY 64
#define JOURNAL_TMP_SUFFIX ".tmp"

struct journal {
    FILE *file;
    char *path;
    size_t pending;
    uint64_t appended;
    uint64_t replayed;
    int read_only;
};

enum journal_error {
    JOURNAL_OK = 0,
    JOURNAL_IO,
    JOURNAL_CORRUPT,
    JOURNAL_BAD_MAGIC,
    JOURNAL_READ_ONLY
};

typedef void (*journal_logger)(const char *message, long line);

static journal_logger logger = NULL;
static enum journal_error last_error = JOURNAL_OK;

void journal_set_logger(journal_logger log)
{
    logger = log;
}

static void journal_log(const char *message, long line)
{
    if (logger != NULL) {
        logger(message, line);
    }
}

static enum journal_error fail(enum journal_error error, const char *message, long line)
{
    last_error = error;
    journal_log(message, line);
    return error;
}

enum journal_error journal_last_error(void)
{
    return last_error;
}

static int write_magic(FILE *file)
{
    return fputs(JOURNAL_MAGIC "\n", file) < 0 ? -1 : 0;
}

static int check_magic(FILE *file)
{
    char header[8] = { 0 };
    if (fgets(header, sizeof(header), file) == NULL) {
        return feof(file) ? 1 : -1;
    }
    return strcmp(header, JOURNAL_MAGIC "\n") == 0 ? 0 : -1;
}

struct journal *journal_open(const char *path, int read_only)
{
    struct journal *j = calloc(1, sizeof(struct journal));
    if (j == NULL) {
        return NULL;
    }
    j->path = malloc(strlen(path) + 1);
    if (j->path == NULL) {
        free(j);
        return NULL;
    }
    strcpy(j->path, path);
    j->read_only = read_only;
    j->file = fopen(path, read_only ? "r" : "a+");
    if (j->file == NULL) {
        fail(JOURNAL_IO, strerror(errno), 0);
        free(j->path);
        free(j);
        return NULL;
    }
    return j;
}

void journal_close(struct journal *j)
{
    if (j == NULL) {
        return;
    }
    if (j->file != NULL) {
        fflush(j->file);
        fclose(j->file);
    }
    free(j->path);
    free(j);
}

int journal_sync(struct journal *j)
{
    if (j->pending == 0) {
        return 0;
    }
    if (fflush(j->file) != 0) {
        return fail(JOURNAL_IO, "flush failed", -1);
    }
    j->pending = 0;
    return 0;
}

int journal_append(struct journal *j, const struct op *op)
{
    if (j->read_only) {
        return fail(JOURNAL_READ_ONLY, "journal opened read-only", -1);
    }
    buffer line = { 0 };
    if (encode_op(&line, op) != 0) {
        buffer_free(&line);
        return fail(JOURNAL_CORRUPT, "record cannot be encoded", -1);
    }
    if (ftell(j->file) == 0 && write_magic(j->file) != 0) {
        buffer_free(&line);
        return fail(JOURNAL_IO, "cannot write header", 0);
    }
    size_t written = fwrite(line.data, 1, line.len, j->file);
    buffer_free(&line);
    if (written == 0) {
        return fail(JOURNAL_IO, "short write", -1);
    }
    j->appended++;
    if (++j->pending >= JOURNAL_SYNC_EVERY) {
        return journal_sync(j);
    }
    return 0;
}

static int apply_op(struct table *table, const struct op *op)
{
    switch (op->kind) {
    case OP_SET:
        return table_put(table, op->key, op->value, op->value_len) != NULL ? 0 : -1;
    case OP_DEL:
        return table_delete(table, op->key) >= 0 ? 0 : -1;
    case OP_PIN:
        return table_pin(table, op->key, 1) ? 0 : -1;
    case OP_EXPIRE:
        return table_expire(table, op->key, op->expires_at) ? 0 : -1;
    case OP_INVALID:
        break;
    }
    return -1;
}

static size_t strip_newline(char *line)
{
    size_t len = strlen(line);
    while (len > 0 && (line[len - 1] == '\n' || line[len - 1] == '\r')) {
        line[--len] = '\0';
    }
    return len;
}

int journal_replay(struct journal *j, struct table *table, struct arena *arena)
{
    rewind(j->file);
    int magic = check_magic(j->file);
    if (magic == 1) {
        return 0;
    }
    if (magic != 0) {
        return fail(JOURNAL_BAD_MAGIC, "not a journal file", 1);
    }
    char *line = malloc(CODEC_MAX_LINE);
    if (line == NULL) {
        return fail(JOURNAL_IO, "out of memory", 0);
    }
    long number = 1;
    int rc = 0;
    while (fgets(line, CODEC_MAX_LINE, j->file) != NULL) {
        number++;
        size_t len = strip_newline(line);
        if (len == 0) {
            continue;
        }
        struct op op;
        if (decode_op(arena, line, len, &op) != 0) {
            rc = fail(JOURNAL_CORRUPT, "undecodable record", number);
            break;
        }
        if (apply_op(table, &op) != 0) {
            rc = fail(JOURNAL_CORRUPT, "record does not apply", number);
            break;
        }
        j->replayed++;
    }
    free(line);
    return rc;
}

struct compact_context {
    FILE *out;
    size_t written;
    int failed;
};

static int write_live_record(const struct record *record, void *context)
{
    struct compact_context *ctx = context;
    buffer line = { 0 };
    if (encode_record(&line, record) != 0 || fwrite(line.data, 1, line.len, ctx->out) != line.len) {
        ctx->failed = 1;
        buffer_free(&line);
        return 1;
    }
    buffer_free(&line);
    ctx->written++;
    return 0;
}

static char *tmp_path_for(const char *path)
{
    size_t len = strlen(path) + strlen(JOURNAL_TMP_SUFFIX) + 1;
    char *tmp = malloc(len);
    if (tmp != NULL) {
        snprintf(tmp, len, "%s%s", path, JOURNAL_TMP_SUFFIX);
    }
    return tmp;
}

int journal_compact(struct journal *j, const struct table *table)
{
    if (j->read_only) {
        return fail(JOURNAL_READ_ONLY, "journal opened read-only", -1);
    }
    char *tmp = tmp_path_for(j->path);
    if (tmp == NULL) {
        return fail(JOURNAL_IO, "out of memory", 0);
    }
    FILE *out = fopen(tmp, "w");
    if (out == NULL) {
        free(tmp);
        return fail(JOURNAL_IO, strerror(errno), 0);
    }
    struct compact_context ctx = { out, 0, 0 };
    write_magic(out);
    table_each(table, write_live_record, &ctx);
    if (fclose(out) != 0 || ctx.failed) {
        remove(tmp);
        free(tmp);
        return fail(JOURNAL_IO, "compaction write failed", -1);
    }
    fclose(j->file);
    if (rename(tmp, j->path) != 0) {
        free(tmp);
        j->file = fopen(j->path, "a+");
        return fail(JOURNAL_IO, strerror(errno), 0);
    }
    free(tmp);
    j->file = fopen(j->path, "a+");
    if (j->file == NULL) {
        return fail(JOURNAL_IO, strerror(errno), 0);
    }
    j->appended = ctx.written;
    j->pending = 0;
    return 0;
}

uint64_t journal_appended(const struct journal *j)
{
    return j->appended;
}

uint64_t journal_replayed(const struct journal *j)
{
    return j->replayed;
}

const char *journal_error_name(enum journal_error error)
{
    switch (error) {
    case JOURNAL_OK:
        return "ok";
    case JOURNAL_IO:
        return "i/o error";
    case JOURNAL_CORRUPT:
        return "corrupt journal";
    case JOURNAL_BAD_MAGIC:
        return "not a journal";
    case JOURNAL_READ_ONLY:
        return "read-only";
    }
    return "unknown";
}
