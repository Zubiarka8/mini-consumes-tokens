#include "orders.h"

#define CLAMP_ADD(total, value, limit) \
    do { \
        (total) += (value); \
        if ((total) > (limit)) { \
            (total) = (limit); \
        } \
    } while (0)

int order_total(const struct item *items, int count) {
    int total = 0;
    for (int i = 0; i < count; i++) {
        if (items[i].active) {
            total += items[i].price * items[i].qty;
        }
    }
    return total;
}

double average(const double *values, int count) {
    if (count == 0) {
        return 0.0;
    }
    double sum = 0.0;
    for (int i = 0; i < count; i++) sum += values[i];
    return sum / count;
}
