//
//  LoanDesk.m - checkouts, returns, renewals and holds.
//
//  The desk ties the Catalog (Catalog.m) to the MemberDirectory
//  (Member.m): it lends a copy when the member may borrow and nobody else
//  holds the title, charges fines on late returns, and hands a returned
//  copy to the next member waiting for that title.
//

#import <Foundation/Foundation.h>
#import "Library.h"

#define LBR_SECONDS_PER_DAY (24 * 60 * 60)
#define LBR_HOLD_DAYS 5

typedef enum {
    LoanResultOK = 0,
    LoanResultUnknownMember,
    LoanResultUnknownCopy,
    LoanResultMemberBlocked,
    LoanResultLimitReached,
    LoanResultCopyUnavailable,
    LoanResultHeldForOther,
    LoanResultRenewalLimit
} LoanResult;

NSString *LBRLoanResultMessage(LoanResult result)
{
    switch (result) {
    case LoanResultOK:
        return @"ok";
    case LoanResultUnknownMember:
        return @"no such member";
    case LoanResultUnknownCopy:
        return @"no such copy";
    case LoanResultMemberBlocked:
        return @"member is blocked by unpaid fines";
    case LoanResultLimitReached:
        return @"member reached the loan limit";
    case LoanResultCopyUnavailable:
        return @"copy is out or damaged";
    case LoanResultHeldForOther:
        return @"title is held for another member";
    case LoanResultRenewalLimit:
        return @"no renewals left";
    }
    return @"unknown result";
}

static NSUInteger LBRDaysBetween(NSDate *from, NSDate *to)
{
    NSTimeInterval seconds = [to timeIntervalSinceDate:from];
    return seconds <= 0 ? 0 : (NSUInteger)ceil(seconds / LBR_SECONDS_PER_DAY);
}

@interface Loan : NSObject
@property (nonatomic, strong) Copy *copy;
@property (nonatomic, strong) Member *member;
@property (nonatomic, strong) NSDate *start;
@property (nonatomic, strong) NSDate *due;
@property (nonatomic, assign) NSUInteger renewals;
- (instancetype)initWithCopy:(Copy *)copy member:(Member *)member at:(NSDate *)now;
- (BOOL)isOverdueAt:(NSDate *)now;
- (NSUInteger)daysOverdueAt:(NSDate *)now;
@end

@implementation Loan

- (instancetype)initWithCopy:(Copy *)copy member:(Member *)member at:(NSDate *)now
{
    self = [super init];
    if (self) {
        _copy = copy;
        _member = member;
        _start = now;
        _due = [now dateByAddingTimeInterval:(NSTimeInterval)[member loanDays] * LBR_SECONDS_PER_DAY];
        _renewals = 0;
    }
    return self;
}

- (BOOL)isOverdueAt:(NSDate *)now
{
    return [now compare:self.due] == NSOrderedDescending;
}

- (NSUInteger)daysOverdueAt:(NSDate *)now
{
    return [self isOverdueAt:now] ? LBRDaysBetween(self.due, now) : 0;
}

@end

@interface Hold : NSObject
@property (nonatomic, strong) Member *member;
@property (nonatomic, copy) NSString *isbn;
@property (nonatomic, strong) NSDate *placed;
@property (nonatomic, strong) Copy *reserved;
@property (nonatomic, strong) NSDate *expires;
@end

@implementation Hold
@end

@interface LoanDesk : NSObject <LBRMemberDelegate>
@property (nonatomic, strong, readonly) Catalog *catalog;
@property (nonatomic, strong, readonly) MemberDirectory *members;
@property (nonatomic, strong, readonly) NSMutableDictionary *loansByBarcode;
@property (nonatomic, strong, readonly) NSMutableArray *holds;
@property (nonatomic, strong, readonly) NSMutableArray *log;
- (instancetype)initWithCatalog:(Catalog *)catalog members:(MemberDirectory *)members;
- (LoanResult)lendBarcode:(NSString *)barcode toMember:(NSString *)memberId at:(NSDate *)now;
- (NSInteger)returnBarcode:(NSString *)barcode at:(NSDate *)now;
- (LoanResult)renewBarcode:(NSString *)barcode at:(NSDate *)now;
- (LoanResult)placeHoldOnISBN:(NSString *)isbn forMember:(NSString *)memberId at:(NSDate *)now;
- (NSArray *)overdueLoansAt:(NSDate *)now;
- (NSUInteger)expireHoldsAt:(NSDate *)now;
@end

@implementation LoanDesk

- (instancetype)initWithCatalog:(Catalog *)catalog members:(MemberDirectory *)members
{
    self = [super init];
    if (self) {
        _catalog = catalog;
        _members = members;
        _loansByBarcode = [NSMutableDictionary dictionary];
        _holds = [NSMutableArray array];
        _log = [NSMutableArray array];
    }
    return self;
}

- (void)record:(NSString *)format, ...
{
    va_list args;
    va_start(args, format);
    NSString *line = [[NSString alloc] initWithFormat:format arguments:args];
    va_end(args);
    [self.log addObject:line];
}

- (Hold *)firstHoldForISBN:(NSString *)isbn
{
    for (Hold *hold in self.holds) {
        if ([hold.isbn isEqualToString:isbn]) {
            return hold;
        }
    }
    return nil;
}

- (LoanResult)lendBarcode:(NSString *)barcode toMember:(NSString *)memberId at:(NSDate *)now
{
    Member *member = [self.members memberWithId:memberId];
    if (member == nil) {
        return LoanResultUnknownMember;
    }
    Copy *copy = [self.catalog copyWithBarcode:barcode];
    if (copy == nil) {
        return LoanResultUnknownCopy;
    }
    if ([member isBlocked]) {
        return LoanResultMemberBlocked;
    }
    if (![member canBorrow]) {
        return LoanResultLimitReached;
    }
    if (self.loansByBarcode[barcode] != nil || ![copy isLendable]) {
        return LoanResultCopyUnavailable;
    }
    Book *book = copy.owner;
    Hold *hold = [self firstHoldForISBN:book.isbn];
    if (hold != nil && hold.member != member) {
        return LoanResultHeldForOther;
    }
    if (hold != nil) {
        [self.holds removeObject:hold];
    }
    Loan *loan = [[Loan alloc] initWithCopy:copy member:member at:now];
    self.loansByBarcode[barcode] = loan;
    [member.activeLoans addObject:barcode];
    [member rememberLoanOf:book.isbn];
    [copy recordLoan];
    [self record:@"lent %@ to %@", barcode, member.memberId];
    return LoanResultOK;
}

- (NSInteger)returnBarcode:(NSString *)barcode at:(NSDate *)now
{
    Loan *loan = self.loansByBarcode[barcode];
    if (loan == nil) {
        return -1;
    }
    NSUInteger late = [loan daysOverdueAt:now];
    [loan.member addFineForDaysOverdue:late];
    [loan.member.activeLoans removeObject:barcode];
    [self.loansByBarcode removeObjectForKey:barcode];
    [self record:@"returned %@ (%lu days late)", barcode, (unsigned long)late];

    Book *book = loan.copy.owner;
    Hold *hold = [self firstHoldForISBN:book.isbn];
    if (hold != nil && hold.reserved == nil) {
        hold.reserved = loan.copy;
        hold.expires = [now dateByAddingTimeInterval:LBR_HOLD_DAYS * LBR_SECONDS_PER_DAY];
        [self record:@"reserved %@ for %@", barcode, hold.member.memberId];
    }
    return (NSInteger)late;
}

- (LoanResult)renewBarcode:(NSString *)barcode at:(NSDate *)now
{
    Loan *loan = self.loansByBarcode[barcode];
    if (loan == nil) {
        return LoanResultUnknownCopy;
    }
    Book *book = loan.copy.owner;
    if ([self firstHoldForISBN:book.isbn] != nil) {
        return LoanResultHeldForOther;
    }
    LBRTierLimits limits = LBRLimitsForTier(loan.member.tier);
    if (loan.renewals >= limits.maxRenewals) {
        return LoanResultRenewalLimit;
    }
    loan.renewals += 1;
    loan.due = [now dateByAddingTimeInterval:(NSTimeInterval)limits.loanDays * LBR_SECONDS_PER_DAY];
    [self record:@"renewed %@ until %@", barcode, loan.due];
    return LoanResultOK;
}

- (LoanResult)placeHoldOnISBN:(NSString *)isbn forMember:(NSString *)memberId at:(NSDate *)now
{
    Member *member = [self.members memberWithId:memberId];
    if (member == nil) {
        return LoanResultUnknownMember;
    }
    Book *book = [self.catalog bookWithISBN:isbn];
    if (book == nil) {
        return LoanResultUnknownCopy;
    }
    if ([member isBlocked]) {
        return LoanResultMemberBlocked;
    }
    Hold *hold = [[Hold alloc] init];
    hold.member = member;
    hold.isbn = book.isbn;
    hold.placed = now;
    [self.holds addObject:hold];
    [self record:@"hold on %@ for %@", book.isbn, member.memberId];
    return LoanResultOK;
}

- (NSArray *)overdueLoansAt:(NSDate *)now
{
    NSMutableArray *overdue = [NSMutableArray array];
    [self.loansByBarcode enumerateKeysAndObjectsUsingBlock:^(id barcode, id loan, BOOL *stop) {
        if ([loan isOverdueAt:now]) {
            [overdue addObject:loan];
        }
    }];
    return overdue;
}

- (NSUInteger)expireHoldsAt:(NSDate *)now
{
    NSIndexSet *expired = [self.holds indexesOfObjectsPassingTest:^BOOL(id hold, NSUInteger idx, BOOL *stop) {
        return [hold expires] != nil && [now compare:[hold expires]] == NSOrderedDescending;
    }];
    [self.holds removeObjectsAtIndexes:expired];
    return [expired count];
}

- (void)memberDidBecomeBlocked:(id)member
{
    [self record:@"blocked %@", [member memberId]];
}

- (void)memberDidSettleFines:(id)member
{
    [self record:@"unblocked %@", [member memberId]];
}

@end

@interface LoanDesk (Reports)
- (NSString *)overdueReportAt:(NSDate *)now;
- (NSDictionary *)loansPerTier;
@end

@implementation LoanDesk (Reports)

- (NSString *)overdueReportAt:(NSDate *)now
{
    NSMutableString *report = [NSMutableString string];
    for (Loan *loan in [self overdueLoansAt:now]) {
        [report appendFormat:@"%@\t%@\t%lu days\n", loan.copy.barcode, loan.member.memberId,
                             (unsigned long)[loan daysOverdueAt:now]];
    }
    return report;
}

- (NSDictionary *)loansPerTier
{
    NSMutableDictionary *counts = [NSMutableDictionary dictionary];
    for (Loan *loan in [self.loansByBarcode allValues]) {
        NSString *tier = LBRTierName(loan.member.tier);
        counts[tier] = @([counts[tier] unsignedIntegerValue] + 1);
    }
    return counts;
}

@end
