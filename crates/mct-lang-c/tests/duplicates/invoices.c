int invoice_sum(const struct line *lines, int n);

#define CAPPED_ADD(sum, amount, cap) \
    do { \
        (sum) += (amount); \
        if ((sum) > (cap)) { \
            (sum) = (cap); \
        } \
    } while (0)

int invoice_sum(const struct line *lines, int n) {
    int amount = 0;
    for (int j = 0; j < n; j++) {
        if (lines[j].active) {
            amount += lines[j].cost * lines[j].count;
        }
    }
    return amount;
}

static int invoice_max(const struct line *lines, int n) {
    int best = 0;
    for (int j = 0; j < n; j++) {
        if (lines[j].cost > best) best = lines[j].cost;
    }
    return best;
}
