//
//  Member.m - library members, their tiers and outstanding fines.
//
//  A member's tier decides how many copies they may hold at once and for
//  how long. Fines accrue per overdue day and block new loans above a
//  threshold until they are paid.
//

#import <Foundation/Foundation.h>
#import "Library.h"

#define LBR_FINE_PER_DAY_CENTS 25
#define LBR_BLOCKING_FINE_CENTS 1000
#define LBR_MEMBER_ID_LENGTH 8

typedef enum {
    MemberTierStudent = 0,
    MemberTierStandard,
    MemberTierPremium,
    MemberTierStaff
} MemberTier;

typedef struct {
    NSUInteger maxLoans;
    NSUInteger loanDays;
    NSUInteger maxRenewals;
} LBRTierLimits;

static const LBRTierLimits LBRLimitsByTier[] = {
    { 3, 14, 1 },
    { 5, 21, 2 },
    { 10, 28, 3 },
    { 20, 42, 5 },
};

LBRTierLimits LBRLimitsForTier(MemberTier tier)
{
    NSUInteger count = sizeof(LBRLimitsByTier) / sizeof(LBRLimitsByTier[0]);
    NSUInteger index = (NSUInteger)tier < count ? (NSUInteger)tier : 0;
    return LBRLimitsByTier[index];
}

NSString *LBRTierName(MemberTier tier)
{
    switch (tier) {
    case MemberTierStudent:
        return @"student";
    case MemberTierStandard:
        return @"standard";
    case MemberTierPremium:
        return @"premium";
    case MemberTierStaff:
        return @"staff";
    }
    return @"unknown";
}

static NSString *LBRFormatCents(NSInteger cents)
{
    return [NSString stringWithFormat:@"%ld.%02ld", (long)(cents / 100), (long)(labs(cents) % 100)];
}

@protocol LBRMemberDelegate <NSObject>
- (void)memberDidBecomeBlocked:(id)member;
- (void)memberDidSettleFines:(id)member;
@end

@interface Member : NSObject {
    NSInteger _fineCents;
    NSMutableArray *_history;
}
@property (nonatomic, copy, readonly) NSString *memberId;
@property (nonatomic, copy) NSString *name;
@property (nonatomic, copy) NSString *email;
@property (nonatomic, assign) MemberTier tier;
@property (nonatomic, strong, readonly) NSMutableSet *activeLoans;
@property (nonatomic, weak) id<LBRMemberDelegate> delegate;
+ (NSString *)generateMemberId;
- (instancetype)initWithName:(NSString *)name email:(NSString *)email tier:(MemberTier)tier;
- (BOOL)canBorrow;
- (NSUInteger)remainingLoans;
- (NSUInteger)loanDays;
- (void)addFineForDaysOverdue:(NSUInteger)days;
- (NSInteger)payFine:(NSInteger)cents;
- (NSInteger)fineCents;
- (BOOL)isBlocked;
- (void)rememberLoanOf:(NSString *)isbn;
- (NSArray *)recentHistory:(NSUInteger)limit;
@end

@implementation Member

+ (NSString *)generateMemberId
{
    NSString *alphabet = @"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    NSMutableString *identifier = [NSMutableString stringWithCapacity:LBR_MEMBER_ID_LENGTH];
    for (NSUInteger i = 0; i < LBR_MEMBER_ID_LENGTH; i++) {
        uint32_t pick = arc4random_uniform((uint32_t)[alphabet length]);
        [identifier appendFormat:@"%C", [alphabet characterAtIndex:pick]];
    }
    return [identifier copy];
}

- (instancetype)initWithName:(NSString *)name email:(NSString *)email tier:(MemberTier)tier
{
    self = [super init];
    if (self) {
        _memberId = [[self class] generateMemberId];
        _name = [name copy];
        _email = [[email lowercaseString] copy];
        _tier = tier;
        _activeLoans = [NSMutableSet set];
        _history = [NSMutableArray array];
        _fineCents = 0;
    }
    return self;
}

- (BOOL)canBorrow
{
    return ![self isBlocked] && [self remainingLoans] > 0;
}

- (NSUInteger)remainingLoans
{
    LBRTierLimits limits = LBRLimitsForTier(self.tier);
    NSUInteger active = [self.activeLoans count];
    return active >= limits.maxLoans ? 0 : limits.maxLoans - active;
}

- (NSUInteger)loanDays
{
    return LBRLimitsForTier(self.tier).loanDays;
}

- (void)addFineForDaysOverdue:(NSUInteger)days
{
    if (days == 0) {
        return;
    }
    BOOL wasBlocked = [self isBlocked];
    NSInteger rate = self.tier == MemberTierStaff ? 0 : LBR_FINE_PER_DAY_CENTS;
    _fineCents += (NSInteger)days * rate;
    if (!wasBlocked && [self isBlocked]) {
        [self.delegate memberDidBecomeBlocked:self];
    }
}

- (NSInteger)payFine:(NSInteger)cents
{
    if (cents <= 0) {
        return _fineCents;
    }
    _fineCents = cents >= _fineCents ? 0 : _fineCents - cents;
    if (_fineCents == 0) {
        [self.delegate memberDidSettleFines:self];
    }
    return _fineCents;
}

- (NSInteger)fineCents
{
    return _fineCents;
}

- (BOOL)isBlocked
{
    return _fineCents >= LBR_BLOCKING_FINE_CENTS;
}

- (void)rememberLoanOf:(NSString *)isbn
{
    [_history insertObject:isbn atIndex:0];
    if ([_history count] > 200) {
        [_history removeLastObject];
    }
}

- (NSArray *)recentHistory:(NSUInteger)limit
{
    NSUInteger count = MIN(limit, [_history count]);
    return [_history subarrayWithRange:NSMakeRange(0, count)];
}

- (NSString *)description
{
    return [NSString stringWithFormat:@"<Member %@ %@ (%@), %lu loans, fine %@>", self.memberId, self.name,
                     LBRTierName(self.tier), (unsigned long)[self.activeLoans count], LBRFormatCents(_fineCents)];
}

@end

@interface MemberDirectory : NSObject
@property (nonatomic, strong, readonly) NSMutableDictionary *membersById;
@property (nonatomic, strong, readonly) NSMutableDictionary *membersByEmail;
- (Member *)registerName:(NSString *)name email:(NSString *)email tier:(MemberTier)tier;
- (Member *)memberWithId:(NSString *)memberId;
- (Member *)memberWithEmail:(NSString *)email;
- (BOOL)removeMemberWithId:(NSString *)memberId;
- (NSArray *)blockedMembers;
- (NSArray *)membersSortedByName;
- (NSInteger)totalOutstandingFines;
@end

@implementation MemberDirectory

- (instancetype)init
{
    self = [super init];
    if (self) {
        _membersById = [NSMutableDictionary dictionary];
        _membersByEmail = [NSMutableDictionary dictionary];
    }
    return self;
}

- (Member *)registerName:(NSString *)name email:(NSString *)email tier:(MemberTier)tier
{
    if ([self memberWithEmail:email] != nil) {
        return nil;
    }
    Member *member = [[Member alloc] initWithName:name email:email tier:tier];
    while (self.membersById[member.memberId] != nil) {
        member = [[Member alloc] initWithName:name email:email tier:tier];
    }
    self.membersById[member.memberId] = member;
    self.membersByEmail[member.email] = member;
    return member;
}

- (Member *)memberWithId:(NSString *)memberId
{
    return self.membersById[[memberId uppercaseString]];
}

- (Member *)memberWithEmail:(NSString *)email
{
    return self.membersByEmail[[email lowercaseString]];
}

- (BOOL)removeMemberWithId:(NSString *)memberId
{
    Member *member = [self memberWithId:memberId];
    if (member == nil || [member.activeLoans count] > 0 || [member fineCents] > 0) {
        return NO;
    }
    [self.membersById removeObjectForKey:member.memberId];
    [self.membersByEmail removeObjectForKey:member.email];
    return YES;
}

- (NSArray *)blockedMembers
{
    NSMutableArray *blocked = [NSMutableArray array];
    for (Member *member in [self.membersById allValues]) {
        if ([member isBlocked]) {
            [blocked addObject:member];
        }
    }
    return blocked;
}

- (NSArray *)membersSortedByName
{
    NSArray *members = [self.membersById allValues];
    return [members sortedArrayUsingComparator:^NSComparisonResult(id left, id right) {
        return [[left name] localizedCaseInsensitiveCompare:[right name]];
    }];
}

- (NSInteger)totalOutstandingFines
{
    NSInteger total = 0;
    for (Member *member in [self.membersById allValues]) {
        total += [member fineCents];
    }
    return total;
}

@end

@interface MemberDirectory (Export)
- (NSString *)csvRepresentation;
@end

@implementation MemberDirectory (Export)

static NSString *LBRCSVField(NSString *value)
{
    if ([value rangeOfCharacterFromSet:[NSCharacterSet characterSetWithCharactersInString:@",\"\n"]].location == NSNotFound) {
        return value;
    }
    NSString *escaped = [value stringByReplacingOccurrencesOfString:@"\"" withString:@"\"\""];
    return [NSString stringWithFormat:@"\"%@\"", escaped];
}

- (NSString *)csvRepresentation
{
    NSMutableString *csv = [NSMutableString stringWithString:@"id,name,email,tier,loans,fine\n"];
    for (Member *member in [self membersSortedByName]) {
        [csv appendFormat:@"%@,%@,%@,%@,%lu,%@\n", member.memberId, LBRCSVField(member.name),
                          LBRCSVField(member.email), LBRTierName(member.tier),
                          (unsigned long)[member.activeLoans count], LBRFormatCents([member fineCents])];
    }
    return csv;
}

@end
