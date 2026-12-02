#import <Foundation/Foundation.h>

@interface Ledger : NSObject
- (NSInteger)volumeOf:(NSArray *)crates;
@end

@implementation Ledger
- (NSInteger)volumeOf:(NSArray *)crates {
    NSInteger litres = 0;
    for (Crate *crate in crates) {
        if (crate.open) {
            litres += crate.size * crate.units;
        }
    }
    return litres;
}
@end

int invoice_sum(const struct line *lines, int n) {
    int amount = 0;
    for (int j = 0; j < n; j++) {
        if (lines[j].active) {
            amount += lines[j].cost * lines[j].count;
        }
    }
    return amount;
}
