#import <Foundation/Foundation.h>

@class EnglishGreeter, Logger;
NSString *UsedHelper(NSString *name);

int main(int argc, const char *argv[]) {
    EnglishGreeter *greeter = [[EnglishGreeter alloc] init];
    NSLog(@"%@", UsedHelper([greeter greet]));
    [Logger flush];
    return 0;
}
