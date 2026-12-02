#import <Foundation/Foundation.h>

@protocol Greeter <NSObject>
- (NSString *)greet;
@end

@protocol UnusedProtocol <NSObject>
@end

@interface EnglishGreeter : NSObject <Greeter>
@end

@implementation EnglishGreeter
- (NSString *)greet { return @"hello"; }
@end

@interface UnusedService : NSObject
@end

@implementation UnusedService
@end

@interface Logger : NSObject
+ (void)flush;
@end

@implementation Logger
+ (void)flush {}
@end

NSString *UsedHelper(NSString *name) { return [name uppercaseString]; }

void UnusedHelper(void) {}
