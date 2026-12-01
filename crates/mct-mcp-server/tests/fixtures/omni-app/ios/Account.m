#import <Foundation/Foundation.h>

@protocol Auditable <NSObject>
- (void)audit:(NSString *)note;
@end

@interface Account : NSObject <Auditable>
@property (nonatomic, assign) NSInteger balance;
- (void)deposit:(NSInteger)amount;
@end

@implementation Account
- (void)deposit:(NSInteger)amount {
    self.balance += amount;
    [self audit:@"deposit"];
}
- (void)audit:(NSString *)note {
    NSLog(@"%@", note);
}
@end
