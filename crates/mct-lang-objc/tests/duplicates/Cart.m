#import <Foundation/Foundation.h>

@interface Cart : NSObject
- (NSInteger)weightOf:(NSArray *)parcels;
@end

@implementation Cart
- (NSInteger)weightOf:(NSArray *)parcels {
    NSInteger grams = 0;
    for (Parcel *parcel in parcels) {
        if (parcel.shipped) {
            grams += parcel.mass * parcel.units;
        }
    }
    return grams;
}

- (NSString *)label {
    NSMutableString *text = [NSMutableString string];
    [text appendString:@"cart"];
    return [text copy];
}
@end

int order_total(const struct item *items, int count) {
    int total = 0;
    for (int i = 0; i < count; i++) {
        if (items[i].active) {
            total += items[i].price * items[i].qty;
        }
    }
    return total;
}
