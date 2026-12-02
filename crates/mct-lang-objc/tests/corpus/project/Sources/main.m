//
//  main.m - the `lbr` command line front end.
//
//  Builds a Catalog (Catalog.m), a MemberDirectory (Member.m) and a
//  LoanDesk (LoanDesk.m), loads the catalog from a pipe-separated file and
//  runs one command against them:
//
//      lbr [-c catalog.txt] [-d days-from-now] <command> [args...]
//

#import <Foundation/Foundation.h>
#import "Library.h"

#define LBR_VERSION @"1.4.0"
#define LBR_DEFAULT_CATALOG @"catalog.txt"
#define LBR_EXIT_USAGE 64
#define LBR_EXIT_DATA 65

typedef int (*LBRCommandHandler)(id app, NSArray *args);

typedef struct {
    const char *name;
    const char *usage;
    int minArgs;
    LBRCommandHandler handler;
} LBRCommand;

static void LBRPrint(NSString *format, ...)
{
    va_list args;
    va_start(args, format);
    NSString *line = [[NSString alloc] initWithFormat:format arguments:args];
    va_end(args);
    fprintf(stdout, "%s\n", [line UTF8String]);
}

static void LBRWarn(NSString *message)
{
    fprintf(stderr, "lbr: %s\n", [message UTF8String]);
}

@interface LibraryApp : NSObject
@property (nonatomic, strong) Catalog *catalog;
@property (nonatomic, strong) MemberDirectory *members;
@property (nonatomic, strong) LoanDesk *desk;
@property (nonatomic, strong) NSDate *now;
@property (nonatomic, copy) NSString *catalogPath;
- (instancetype)initWithCatalogPath:(NSString *)path now:(NSDate *)now;
- (BOOL)loadCatalog;
- (void)seedMembers;
@end

@implementation LibraryApp

- (instancetype)initWithCatalogPath:(NSString *)path now:(NSDate *)now
{
    self = [super init];
    if (self) {
        _catalogPath = [path copy];
        _now = now;
        _catalog = [[Catalog alloc] init];
        _members = [[MemberDirectory alloc] init];
        _desk = [[LoanDesk alloc] initWithCatalog:_catalog members:_members];
    }
    return self;
}

- (BOOL)loadCatalog
{
    NSError *error = nil;
    NSString *contents = [NSString stringWithContentsOfFile:self.catalogPath
                                                   encoding:NSUTF8StringEncoding
                                                      error:&error];
    if (contents == nil) {
        LBRWarn([NSString stringWithFormat:@"cannot read %@: %@", self.catalogPath, [error localizedDescription]]);
        return NO;
    }
    NSMutableArray *problems = [NSMutableArray array];
    NSArray *lines = [contents componentsSeparatedByString:@"\n"];
    NSUInteger imported = [self.catalog importLines:lines errors:problems];
    for (NSString *problem in problems) {
        LBRWarn(problem);
    }
    return imported > 0 || [problems count] == 0;
}

- (void)seedMembers
{
    Member *member = [self.members registerName:@"Desk Account" email:@"desk@library.invalid" tier:MemberTierStaff];
    member.delegate = self.desk;
}

@end

static int LBRCommandSearch(id app, NSArray *args)
{
    LibraryApp *library = app;
    NSString *query = [args componentsJoinedByString:@" "];
    NSArray *books = [library.catalog searchFor:query sortedBy:CatalogSortTitle];
    for (Book *book in books) {
        LBRPrint(@"%@  %@", book.isbn, [book summary]);
    }
    LBRPrint(@"%lu result(s)", (unsigned long)[books count]);
    return 0;
}

static int LBRCommandShow(id app, NSArray *args)
{
    LibraryApp *library = app;
    Book *book = [library.catalog bookWithISBN:args[0]];
    if (book == nil) {
        LBRWarn(@"no such book");
        return LBR_EXIT_DATA;
    }
    LBRPrint(@"%@", [book citation]);
    for (Copy *copy in book.copies) {
        LBRPrint(@"  %@", [copy summary]);
    }
    return 0;
}

static int LBRCommandJoin(id app, NSArray *args)
{
    LibraryApp *library = app;
    MemberTier tier = [args count] > 2 ? (MemberTier)[args[2] integerValue] : MemberTierStandard;
    Member *member = [library.members registerName:args[0] email:args[1] tier:tier];
    if (member == nil) {
        LBRWarn(@"email already registered");
        return LBR_EXIT_DATA;
    }
    member.delegate = library.desk;
    LBRPrint(@"%@", member.memberId);
    return 0;
}

static int LBRCommandLend(id app, NSArray *args)
{
    LibraryApp *library = app;
    LoanResult result = [library.desk lendBarcode:args[0] toMember:args[1] at:library.now];
    LBRPrint(@"%@", LBRLoanResultMessage(result));
    return result == LoanResultOK ? 0 : LBR_EXIT_DATA;
}

static int LBRCommandReturn(id app, NSArray *args)
{
    LibraryApp *library = app;
    NSInteger late = [library.desk returnBarcode:args[0] at:library.now];
    if (late < 0) {
        LBRWarn(@"copy is not on loan");
        return LBR_EXIT_DATA;
    }
    LBRPrint(@"returned, %ld day(s) late", (long)late);
    return 0;
}

static int LBRCommandRenew(id app, NSArray *args)
{
    LibraryApp *library = app;
    LoanResult result = [library.desk renewBarcode:args[0] at:library.now];
    LBRPrint(@"%@", LBRLoanResultMessage(result));
    return result == LoanResultOK ? 0 : LBR_EXIT_DATA;
}

static int LBRCommandHold(id app, NSArray *args)
{
    LibraryApp *library = app;
    LoanResult result = [library.desk placeHoldOnISBN:args[0] forMember:args[1] at:library.now];
    LBRPrint(@"%@", LBRLoanResultMessage(result));
    return result == LoanResultOK ? 0 : LBR_EXIT_DATA;
}

static int LBRCommandOverdue(id app, NSArray *args)
{
    LibraryApp *library = app;
    NSString *report = [library.desk overdueReportAt:library.now];
    LBRPrint(@"%@", [report length] > 0 ? report : @"nothing overdue");
    return 0;
}

static int LBRCommandStats(id app, NSArray *args)
{
    LibraryApp *library = app;
    LBRPrint(@"books: %lu", (unsigned long)[library.catalog bookCount]);
    LBRPrint(@"copies: %lu", (unsigned long)[library.catalog copyCount]);
    [[library.catalog copiesByCondition] enumerateKeysAndObjectsUsingBlock:^(id key, id value, BOOL *stop) {
        LBRPrint(@"  %@: %@", key, value);
    }];
    LBRPrint(@"fines outstanding: %ld", (long)[library.members totalOutstandingFines]);
    return 0;
}

static int LBRCommandMembers(id app, NSArray *args)
{
    LibraryApp *library = app;
    LBRPrint(@"%@", [library.members csvRepresentation]);
    return 0;
}

static int LBRCommandPay(id app, NSArray *args)
{
    LibraryApp *library = app;
    Member *member = [library.members memberWithId:args[0]];
    if (member == nil) {
        LBRWarn(@"no such member");
        return LBR_EXIT_DATA;
    }
    NSInteger left = [member payFine:[args[1] integerValue]];
    LBRPrint(@"fine left: %ld", (long)left);
    return 0;
}

static int LBRCommandHistory(id app, NSArray *args)
{
    LibraryApp *library = app;
    Member *member = [library.members memberWithId:args[0]];
    if (member == nil) {
        LBRWarn(@"no such member");
        return LBR_EXIT_DATA;
    }
    for (NSString *isbn in [member recentHistory:20]) {
        LBRPrint(@"%@", isbn);
    }
    return 0;
}

static const LBRCommand LBRCommands[] = {
    { "search", "search <words...>", 0, LBRCommandSearch },
    { "show", "show <isbn>", 1, LBRCommandShow },
    { "join", "join <name> <email> [tier]", 2, LBRCommandJoin },
    { "lend", "lend <barcode> <member>", 2, LBRCommandLend },
    { "return", "return <barcode>", 1, LBRCommandReturn },
    { "renew", "renew <barcode>", 1, LBRCommandRenew },
    { "hold", "hold <isbn> <member>", 2, LBRCommandHold },
    { "overdue", "overdue", 0, LBRCommandOverdue },
    { "stats", "stats", 0, LBRCommandStats },
    { "members", "members", 0, LBRCommandMembers },
    { "pay", "pay <member> <cents>", 2, LBRCommandPay },
    { "history", "history <member>", 1, LBRCommandHistory },
};

static const LBRCommand *LBRFindCommand(const char *name)
{
    size_t count = sizeof(LBRCommands) / sizeof(LBRCommands[0]);
    for (size_t i = 0; i < count; i++) {
        if (strcmp(LBRCommands[i].name, name) == 0) {
            return &LBRCommands[i];
        }
    }
    return NULL;
}

static void LBRPrintUsage(void)
{
    LBRPrint(@"lbr %@", LBR_VERSION);
    LBRPrint(@"usage: lbr [-c catalog] [-d days] <command> [args...]");
    size_t count = sizeof(LBRCommands) / sizeof(LBRCommands[0]);
    for (size_t i = 0; i < count; i++) {
        LBRPrint(@"  %s", LBRCommands[i].usage);
    }
}

int main(int argc, const char *argv[])
{
    @autoreleasepool {
        NSString *catalogPath = LBR_DEFAULT_CATALOG;
        NSTimeInterval offset = 0;
        int index = 1;
        while (index < argc && argv[index][0] == '-') {
            if (strcmp(argv[index], "-c") == 0 && index + 1 < argc) {
                catalogPath = [NSString stringWithUTF8String:argv[index + 1]];
                index += 2;
            } else if (strcmp(argv[index], "-d") == 0 && index + 1 < argc) {
                offset = atof(argv[index + 1]) * 24 * 60 * 60;
                index += 2;
            } else {
                LBRPrintUsage();
                return LBR_EXIT_USAGE;
            }
        }
        if (index >= argc) {
            LBRPrintUsage();
            return LBR_EXIT_USAGE;
        }
        const LBRCommand *command = LBRFindCommand(argv[index]);
        if (command == NULL) {
            LBRWarn([NSString stringWithFormat:@"unknown command %s", argv[index]]);
            return LBR_EXIT_USAGE;
        }
        NSMutableArray *args = [NSMutableArray array];
        for (int i = index + 1; i < argc; i++) {
            [args addObject:[NSString stringWithUTF8String:argv[i]]];
        }
        if ((int)[args count] < command->minArgs) {
            LBRWarn([NSString stringWithFormat:@"usage: lbr %s", command->usage]);
            return LBR_EXIT_USAGE;
        }
        NSDate *now = [NSDate dateWithTimeIntervalSinceNow:offset];
        LibraryApp *app = [[LibraryApp alloc] initWithCatalogPath:catalogPath now:now];
        if (![app loadCatalog]) {
            return LBR_EXIT_DATA;
        }
        [app seedMembers];
        return command->handler(app, args);
    }
}
