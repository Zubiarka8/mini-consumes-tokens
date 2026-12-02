#import <Foundation/Foundation.h>
#import "Coverage.h"

// NS_ENUM and NS_OPTIONS: the usual way to declare an enum.
typedef NS_ENUM(NSInteger, Mood) {
    MoodHappy,
    MoodSleepy,
};

typedef NS_OPTIONS(NSUInteger, Trait) {
    TraitLoyal = 1 << 0,
};

// Globals: a variable and a constant.
NSInteger gCounter = 0;
static NSString *const kGreeting = @"hello";

// C functions with and without parameters and a return value.
void ResetCounter(void) {
    gCounter = 0;
}

NSInteger AddNumbers(NSInteger a, NSInteger b) {
    NSInteger sum = a + b;
    return sum;
}

// A protocol extending another.
@protocol Speaker <NSObject>
- (NSString *)speak;
@optional
- (void)whisper:(NSString *)text;
@end

// A class with a superclass, a protocol, ivars, properties and methods.
@interface Animal : NSObject <Speaker> {
    NSInteger _age;
}
@property (nonatomic, copy) NSString *name;
@property (nonatomic) NSInteger legs;
+ (instancetype)animalNamed:(NSString *)name;
- (instancetype)initWithName:(NSString *)name legs:(NSInteger)legs;
- (NSString *)speak;
- (void)describe;
@end

@implementation Animal

+ (instancetype)animalNamed:(NSString *)name {
    return [[self alloc] initWithName:name legs:4];
}

- (instancetype)initWithName:(NSString *)name legs:(NSInteger)legs {
    self = [super init];
    if (self) {
        _name = [name copy];
        _legs = legs;
    }
    return self;
}

- (NSString *)speak {
    return @"...";
}

- (void)describe {
    NSString *line = [NSString stringWithFormat:@"%@ says %@", self.name, [self speak]];
    NSLog(@"%@", line);
    ResetCounter();
}

@end

// A subclass overriding a method.
@interface Dog : Animal
- (void)fetch:(NSString *)item times:(NSInteger)times;
@end

@implementation Dog

- (NSString *)speak {
    return @"woof";
}

- (void)fetch:(NSString *)item times:(NSInteger)times {
    for (NSInteger i = 0; i < times; i++) {
        NSLog(@"%@", item);
    }
    gCounter = AddNumbers(gCounter, times);
}

@end

// A category: the language's way to add methods to an existing class.
@interface Animal (Grooming)
- (void)groom;
@end

@implementation Animal (Grooming)
- (void)groom {
    [self describe];
}
@end
