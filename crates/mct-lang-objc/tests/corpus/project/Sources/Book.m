//
//  Book.m - a catalogued title and its physical copies.
//
//  A Book is the bibliographic record (title, authors, ISBN); each Copy is
//  one physical item on a shelf that members can borrow. Copies know their
//  condition so the loan desk can refuse to lend a damaged one.
//

#import <Foundation/Foundation.h>
#import "Library.h"

#define LBR_ISBN_LENGTH 13
#define LBR_MAX_AUTHORS 8
#define LBR_SHELF_PREFIX @"SH-"

typedef enum {
    CopyConditionNew = 0,
    CopyConditionGood,
    CopyConditionWorn,
    CopyConditionDamaged,
    CopyConditionLost
} CopyCondition;

static NSString *const LBRBookErrorDomain = @"LBRBookErrorDomain";

static BOOL LBRIsDigit(unichar c)
{
    return c >= '0' && c <= '9';
}

NSString *LBRNormalizeISBN(NSString *raw)
{
    NSMutableString *digits = [NSMutableString stringWithCapacity:LBR_ISBN_LENGTH];
    for (NSUInteger i = 0; i < [raw length]; i++) {
        unichar c = [raw characterAtIndex:i];
        if (LBRIsDigit(c)) {
            [digits appendFormat:@"%C", c];
        }
    }
    return [digits copy];
}

BOOL LBRISBNChecksumIsValid(NSString *isbn)
{
    if ([isbn length] != LBR_ISBN_LENGTH) {
        return NO;
    }
    NSInteger sum = 0;
    for (NSUInteger i = 0; i < LBR_ISBN_LENGTH; i++) {
        NSInteger digit = [isbn characterAtIndex:i] - '0';
        sum += (i % 2 == 0) ? digit : digit * 3;
    }
    return sum % 10 == 0;
}

NSString *LBRConditionName(CopyCondition condition)
{
    switch (condition) {
    case CopyConditionNew:
        return @"new";
    case CopyConditionGood:
        return @"good";
    case CopyConditionWorn:
        return @"worn";
    case CopyConditionDamaged:
        return @"damaged";
    case CopyConditionLost:
        return @"lost";
    }
    return @"unknown";
}

@protocol LBRDescribable <NSObject>
- (NSString *)summary;
@optional
- (NSDictionary *)detailFields;
@end

@interface Copy : NSObject <LBRDescribable> {
    NSUInteger _timesLent;
}
@property (nonatomic, copy) NSString *barcode;
@property (nonatomic, copy) NSString *shelf;
@property (nonatomic, assign) CopyCondition condition;
@property (nonatomic, weak) id owner;
- (instancetype)initWithBarcode:(NSString *)barcode shelf:(NSString *)shelf;
- (BOOL)isLendable;
- (void)recordLoan;
- (void)degrade;
- (NSUInteger)timesLent;
@end

@implementation Copy

- (instancetype)initWithBarcode:(NSString *)barcode shelf:(NSString *)shelf
{
    self = [super init];
    if (self) {
        _barcode = [barcode copy];
        _shelf = [shelf hasPrefix:LBR_SHELF_PREFIX] ? [shelf copy] : [LBR_SHELF_PREFIX stringByAppendingString:shelf];
        _condition = CopyConditionNew;
        _timesLent = 0;
    }
    return self;
}

- (BOOL)isLendable
{
    return self.condition != CopyConditionDamaged && self.condition != CopyConditionLost;
}

- (void)recordLoan
{
    _timesLent += 1;
    if (_timesLent % 25 == 0) {
        [self degrade];
    }
}

- (void)degrade
{
    if (self.condition < CopyConditionDamaged) {
        self.condition = self.condition + 1;
    }
}

- (NSUInteger)timesLent
{
    return _timesLent;
}

- (NSString *)summary
{
    return [NSString stringWithFormat:@"%@ on %@ (%@)", self.barcode, self.shelf, LBRConditionName(self.condition)];
}

- (NSDictionary *)detailFields
{
    return @{
        @"barcode" : self.barcode,
        @"shelf" : self.shelf,
        @"condition" : LBRConditionName(self.condition),
        @"timesLent" : @(_timesLent),
    };
}

@end

@interface Book : NSObject <LBRDescribable>
@property (nonatomic, copy, readonly) NSString *isbn;
@property (nonatomic, copy) NSString *title;
@property (nonatomic, copy) NSArray *authors;
@property (nonatomic, assign) NSInteger year;
@property (nonatomic, strong, readonly) NSMutableArray *copies;
+ (instancetype)bookWithISBN:(NSString *)isbn title:(NSString *)title error:(NSError **)error;
- (instancetype)initWithISBN:(NSString *)isbn title:(NSString *)title;
- (Copy *)addCopyWithBarcode:(NSString *)barcode shelf:(NSString *)shelf;
- (Copy *)firstLendableCopy;
- (NSArray *)lendableCopies;
- (BOOL)removeCopyWithBarcode:(NSString *)barcode;
- (BOOL)matchesQuery:(NSString *)query;
@end

@implementation Book

+ (instancetype)bookWithISBN:(NSString *)isbn title:(NSString *)title error:(NSError **)error
{
    NSString *normalized = LBRNormalizeISBN(isbn);
    if (!LBRISBNChecksumIsValid(normalized)) {
        if (error != NULL) {
            *error = [NSError errorWithDomain:LBRBookErrorDomain
                                         code:1
                                     userInfo:@{ NSLocalizedDescriptionKey : @"invalid ISBN" }];
        }
        return nil;
    }
    return [[self alloc] initWithISBN:normalized title:title];
}

- (instancetype)initWithISBN:(NSString *)isbn title:(NSString *)title
{
    self = [super init];
    if (self) {
        _isbn = [isbn copy];
        _title = [title copy];
        _authors = @[];
        _copies = [NSMutableArray array];
    }
    return self;
}

- (Copy *)addCopyWithBarcode:(NSString *)barcode shelf:(NSString *)shelf
{
    Copy *copy = [[Copy alloc] initWithBarcode:barcode shelf:shelf];
    copy.owner = self;
    [self.copies addObject:copy];
    return copy;
}

- (Copy *)firstLendableCopy
{
    for (Copy *copy in self.copies) {
        if ([copy isLendable]) {
            return copy;
        }
    }
    return nil;
}

- (NSArray *)lendableCopies
{
    NSPredicate *lendable = [NSPredicate predicateWithBlock:^BOOL(id object, NSDictionary *bindings) {
        return [object isLendable];
    }];
    return [self.copies filteredArrayUsingPredicate:lendable];
}

- (BOOL)removeCopyWithBarcode:(NSString *)barcode
{
    NSUInteger index = [self.copies indexOfObjectPassingTest:^BOOL(id object, NSUInteger idx, BOOL *stop) {
        return [[object barcode] isEqualToString:barcode];
    }];
    if (index == NSNotFound) {
        return NO;
    }
    [self.copies removeObjectAtIndex:index];
    return YES;
}

- (BOOL)matchesQuery:(NSString *)query
{
    if ([query length] == 0) {
        return YES;
    }
    NSStringCompareOptions options = NSCaseInsensitiveSearch | NSDiacriticInsensitiveSearch;
    if ([self.title rangeOfString:query options:options].location != NSNotFound) {
        return YES;
    }
    for (NSString *author in self.authors) {
        if ([author rangeOfString:query options:options].location != NSNotFound) {
            return YES;
        }
    }
    return [self.isbn isEqualToString:LBRNormalizeISBN(query)];
}

- (NSString *)summary
{
    NSString *authors = [self.authors componentsJoinedByString:@", "];
    return [NSString stringWithFormat:@"%@ by %@ (%ld), %lu copies", self.title, authors, (long)self.year,
                     (unsigned long)[self.copies count]];
}

- (NSDictionary *)detailFields
{
    NSMutableArray *copies = [NSMutableArray array];
    for (Copy *copy in self.copies) {
        [copies addObject:[copy detailFields]];
    }
    return @{
        @"isbn" : self.isbn,
        @"title" : self.title,
        @"authors" : self.authors,
        @"year" : @(self.year),
        @"copies" : copies,
    };
}

- (BOOL)isEqual:(id)other
{
    if (self == other) {
        return YES;
    }
    if (![other isKindOfClass:[Book class]]) {
        return NO;
    }
    return [self.isbn isEqualToString:[other isbn]];
}

- (NSUInteger)hash
{
    return [self.isbn hash];
}

@end

@interface Book (Citation)
- (NSString *)citation;
- (NSString *)sortKey;
@end

@implementation Book (Citation)

- (NSString *)citation
{
    NSString *first = [self.authors firstObject] ?: @"Anonymous";
    NSString *rest = [self.authors count] > 1 ? @" et al." : @"";
    return [NSString stringWithFormat:@"%@%@. %@. %ld.", first, rest, self.title, (long)self.year];
}

- (NSString *)sortKey
{
    NSString *title = [self.title lowercaseString];
    for (NSString *article in @[ @"the ", @"a ", @"an " ]) {
        if ([title hasPrefix:article]) {
            title = [title substringFromIndex:[article length]];
            break;
        }
    }
    return [title stringByAppendingString:self.isbn];
}

@end
