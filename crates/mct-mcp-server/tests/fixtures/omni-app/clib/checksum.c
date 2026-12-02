#include <stdint.h>

#define BLOCK_SIZE 64

struct digest {
    uint32_t sum;
};

static uint32_t mix(uint32_t acc, uint8_t byte) {
    return acc * 31 + byte;
}

uint32_t checksum(const uint8_t *data, int len) {
    uint32_t acc = 0;
    for (int i = 0; i < len; i++) {
        acc = mix(acc, data[i]);
    }
    return acc;
}
