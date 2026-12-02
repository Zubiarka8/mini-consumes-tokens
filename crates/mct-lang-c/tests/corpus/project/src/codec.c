/*
 * codec.c - text encoding of records for the journal and `kv dump`.
 *
 * One record per line: `SET <key> <len> <escaped value>` or `DEL <key>`.
 * Keys may not contain spaces or control characters; values are escaped
 * so that a line never contains a raw newline.
 */

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "kv.h"

#define CODEC_MAX_KEY 256
#define CODEC_MAX_LINE 65536
#define HEX_DIGIT(n) ("0123456789abcdef"[(n) & 0xf])

enum op_kind {
    OP_SET,
    OP_DEL,
    OP_PIN,
    OP_EXPIRE,
    OP_INVALID
};

struct op {
    enum op_kind kind;
    const char *key;
    const char *value;
    size_t value_len;
    uint64_t expires_at;
};

typedef struct {
    char *data;
    size_t len;
    size_t cap;
} buffer;

static const char *const op_names[] = { "SET", "DEL", "PIN", "EXPIRE" };

static int buffer_reserve(buffer *b, size_t extra)
{
    if (b->len + extra <= b->cap) {
        return 0;
    }
    size_t cap = b->cap == 0 ? 64 : b->cap;
    while (cap < b->len + extra) {
        cap *= 2;
    }
    char *data = realloc(b->data, cap);
    if (data == NULL) {
        return -1;
    }
    b->data = data;
    b->cap = cap;
    return 0;
}

int buffer_append(buffer *b, const char *text, size_t len)
{
    if (buffer_reserve(b, len + 1) != 0) {
        return -1;
    }
    memcpy(b->data + b->len, text, len);
    b->len += len;
    b->data[b->len] = '\0';
    return 0;
}

int buffer_append_str(buffer *b, const char *text)
{
    return buffer_append(b, text, strlen(text));
}

int buffer_append_char(buffer *b, char c)
{
    return buffer_append(b, &c, 1);
}

int buffer_append_u64(buffer *b, uint64_t value)
{
    char digits[24];
    int n = snprintf(digits, sizeof(digits), "%llu", (unsigned long long)value);
    if (n < 0) {
        return -1;
    }
    return buffer_append(b, digits, (size_t)n);
}

void buffer_free(buffer *b)
{
    free(b->data);
    b->data = NULL;
    b->len = 0;
    b->cap = 0;
}

int key_is_valid(const char *key)
{
    size_t len = strlen(key);
    if (len == 0 || len > CODEC_MAX_KEY) {
        return 0;
    }
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)key[i];
        if (c <= ' ' || c == 0x7f) {
            return 0;
        }
    }
    return 1;
}

static int escape_value(buffer *out, const char *value, size_t len)
{
    for (size_t i = 0; i < len; i++) {
        unsigned char c = (unsigned char)value[i];
        int rc;
        switch (c) {
        case '\\':
            rc = buffer_append_str(out, "\\\\");
            break;
        case '\n':
            rc = buffer_append_str(out, "\\n");
            break;
        case '\t':
            rc = buffer_append_str(out, "\\t");
            break;
        default:
            if (c < 0x20 || c == 0x7f) {
                char hex[4] = { '\\', 'x', HEX_DIGIT(c >> 4), HEX_DIGIT(c) };
                rc = buffer_append(out, hex, sizeof(hex));
            } else {
                rc = buffer_append_char(out, (char)c);
            }
        }
        if (rc != 0) {
            return rc;
        }
    }
    return 0;
}

static int hex_value(char c)
{
    if (c >= '0' && c <= '9') {
        return c - '0';
    }
    if (c >= 'a' && c <= 'f') {
        return c - 'a' + 10;
    }
    if (c >= 'A' && c <= 'F') {
        return c - 'A' + 10;
    }
    return -1;
}

static int unescape_value(buffer *out, const char *text, size_t len)
{
    for (size_t i = 0; i < len; i++) {
        char c = text[i];
        if (c != '\\') {
            if (buffer_append_char(out, c) != 0) {
                return -1;
            }
            continue;
        }
        if (++i >= len) {
            return -1;
        }
        switch (text[i]) {
        case '\\':
            c = '\\';
            break;
        case 'n':
            c = '\n';
            break;
        case 't':
            c = '\t';
            break;
        case 'x': {
            if (i + 2 >= len) {
                return -1;
            }
            int hi = hex_value(text[i + 1]);
            int lo = hex_value(text[i + 2]);
            if (hi < 0 || lo < 0) {
                return -1;
            }
            c = (char)(hi * 16 + lo);
            i += 2;
            break;
        }
        default:
            return -1;
        }
        if (buffer_append_char(out, c) != 0) {
            return -1;
        }
    }
    return 0;
}

int encode_op(buffer *out, const struct op *op)
{
    if (op->kind == OP_INVALID || !key_is_valid(op->key)) {
        return -1;
    }
    buffer_append_str(out, op_names[op->kind]);
    buffer_append_char(out, ' ');
    buffer_append_str(out, op->key);
    switch (op->kind) {
    case OP_SET:
        buffer_append_char(out, ' ');
        buffer_append_u64(out, op->value_len);
        buffer_append_char(out, ' ');
        if (escape_value(out, op->value, op->value_len) != 0) {
            return -1;
        }
        break;
    case OP_EXPIRE:
        buffer_append_char(out, ' ');
        buffer_append_u64(out, op->expires_at);
        break;
    default:
        break;
    }
    return buffer_append_char(out, '\n');
}

enum op_kind op_kind_from(const char *word, size_t len)
{
    for (size_t i = 0; i < sizeof(op_names) / sizeof(op_names[0]); i++) {
        if (strlen(op_names[i]) == len && memcmp(op_names[i], word, len) == 0) {
            return (enum op_kind)i;
        }
    }
    return OP_INVALID;
}

static const char *next_word(const char *cursor, const char *end, size_t *len)
{
    const char *start = cursor;
    while (cursor < end && *cursor != ' ') {
        cursor++;
    }
    *len = (size_t)(cursor - start);
    return start;
}

int decode_op(struct arena *arena, const char *line, size_t len, struct op *out)
{
    const char *end = line + len;
    size_t word_len = 0;
    const char *word = next_word(line, end, &word_len);
    memset(out, 0, sizeof(*out));
    out->kind = op_kind_from(word, word_len);
    if (out->kind == OP_INVALID) {
        return -1;
    }
    const char *cursor = word + word_len + 1;
    if (cursor > end) {
        return -1;
    }
    word = next_word(cursor, end, &word_len);
    out->key = arena_strndup(arena, word, word_len);
    if (out->key == NULL || !key_is_valid(out->key)) {
        return -1;
    }
    cursor = word + word_len + 1;
    if (out->kind == OP_DEL || out->kind == OP_PIN) {
        return cursor > end ? 0 : -1;
    }
    word = next_word(cursor, end, &word_len);
    uint64_t number = 0;
    if (!sv_parse_u64(sv_slice(sv_from(word), 0, word_len), &number)) {
        return -1;
    }
    if (out->kind == OP_EXPIRE) {
        out->expires_at = number;
        return 0;
    }
    cursor = word + word_len + 1;
    buffer value = { 0 };
    if (cursor <= end && unescape_value(&value, cursor, (size_t)(end - cursor)) != 0) {
        buffer_free(&value);
        return -1;
    }
    if (value.len != number) {
        buffer_free(&value);
        return -1;
    }
    out->value = arena_copy(arena, value.data != NULL ? value.data : "", value.len);
    out->value_len = value.len;
    buffer_free(&value);
    return 0;
}

int encode_record(buffer *out, const struct record *record)
{
    struct op op = { OP_SET, record->key, record->value, record->value_len, 0 };
    return encode_op(out, &op);
}
