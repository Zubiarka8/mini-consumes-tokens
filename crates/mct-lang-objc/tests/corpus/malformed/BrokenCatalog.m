//
//  Catalog.m - the searchable collection of books.
//
//  The catalog owns every Book (Book.m) and indexes them by ISBN, by copy
//  barcode and by lowercase title words, so the loan desk can resolve a
//  scanned barcode and the front end can search by any word of a title.
//

#import <Foundation/Foundation.h>
#import "Library.h"

#define LBR_MIN_WORD_LENGTH 3
#define LBR_SEARCH_LIMIT 50

typedef enum {
    CatalogSortTitle = 0,
    CatalogSortYear,
    CatalogSortAvailability
} CatalogSort;

typedef void (^LBRCatalogObserver)(NSString *event, id book);

static NSCharacterSet *LBRWordSeparators(void)
{
    static NSCharacterSet *separators = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSMutableCharacterSet *set = [NSMutableCharacterSet whitespaceAndNewlineCharacterSet];
        [set formUnionWithCharacterSet:[NSCharacterSet punctuationCharacterSet]];
        separators = [set copy];
    });
    return separators;
}

NSArray *LBRTitleWords(NSString *title)
{
    NSMutableArray *words = [NSMutableArray array];
    for (NSString *word in [[title lowercaseString] componentsSeparatedByCharactersInSet:LBRWordSeparators()]) {
        if ([word length] >= LBR_MIN_WORD_LENGTH) {
            [words addObject:word];
        }
    }
    return words;
}

@interface Catalog : NSObject
@property (nonatomic, strong, readonly) NSMutableDictionary *booksByISBN;
@property (nonatomic, strong, readonly) NSMutableDictionary *copiesByBarcode;
@property (nonatomic, strong, readonly) NSMutableDictionary *isbnsByWord;
@property (nonatomic, copy) LBRCatalogObserver observer;
- (Book *)addBookWithISBN:(NSString *)isbn title:(NSString *)title authors:(NSArray *)authors year:(NSInteger)year error:(NSError **)error;
- (Copy *)addCopyOfISBN:(NSString *)isbn barcode:(NSString *)barcode shelf:(NSString *)shelf;
- (Book *)bookWithISBN:(NSString *)isbn;
- (Copy *)copyWithBarcode:(NSString *)barcode;
- (BOOL)withdrawCopyWithBarcode:(NSString *)barcode;
- (NSArray *)searchFor:(NSString *)query sortedBy:(CatalogSort)sort;
- (NSArray *)booksOnShelf:(NSString *)shelf;
- (NSUInteger)bookCount;
- (NSUInteger)copyCount;
@end

@implementation Catalog

- (instancetype)init
{
    self = [super init];
    if (self) {
        _booksByISBN = [NSMutableDictionary dictionary];
        _copiesByBarcode = [NSMutableDictionary dictionary];
        _isbnsByWord = [NSMutableDictionary dictionary];
    }
    return self;
}

- (void)notify:(NSString *)event book:(Book *)book
{
    if (self.observer != nil) {
        self.observer(event, book);
    }
}

- (void)indexWordsOfBook:(Book *)book
{
    for (NSString *word in LBRTitleWords(book.title)) {
        NSMutableSet *isbns = self.isbnsByWord[word];
        if (isbns == nil) {
            isbns = [NSMutableSet set];
            self.isbnsByWord[word] = isbns;
        }
        [isbns addObject:book.isbn];
    }
}

- (void)unindexWordsOfBook:(Book *)book
{
    for (NSString *word in LBRTitleWords(book.title)) {
        NSMutableSet *isbns = self.isbnsByWord[word];
        [isbns removeObject:book.isbn];
        if ([isbns count] == 0) {
            [self.isbnsByWord removeObjectForKey:word];
        }
    }
}

- (Book *)addBookWithISBN:(NSString *)isbn title:(NSString *)title authors:(NSArray *)authors year:(NSInteger)year error:(NSError **)error
{
    Book *book = [Book bookWithISBN:isbn title:title error:error];
    if (book == nil) {
        return nil;
    }
    Book *existing = [self bookWithISBN:book.isbn];
    if (existing != nil) {
        return existing;
    }
    book.authors = authors;
    book.year = year;
    self.booksByISBN[book.isbn] = book;
    [self indexWordsOfBook:book];
    [self notify:@"added" book:book];
    return book;
}

- (Copy *)addCopyOfISBN:(NSString *)isbn barcode:(NSString *)barcode shelf:(NSString *)shelf
{
    Book *book = [self bookWithISBN:isbn];
    if (book == nil || self.copiesByBarcode[barcode] != nil) {
        return nil;
    }
    Copy *copy = [book addCopyWithBarcode:barcode shelf:shelf];
    self.copiesByBarcode[barcode] = copy;
    [self notify:@"copy-added" book:book];
    return copy;
}

// bookWithISBN: lost the closing bracket of its subscript and its brace.
- (Book *)bookWithISBN:(NSString *)isbn
{
    return self.booksByISBN[LBRNormalizeISBN(isbn);

- (Copy *)copyWithBarcode:(NSString *)barcode
{
    return self.copiesByBarcode[barcode];
}

- (BOOL)withdrawCopyWithBarcode:(NSString *)barcode
{
    Copy *copy = [self copyWithBarcode:barcode];
    if (copy == nil) {
        return NO;
    }
    Book *book = copy.owner;
    [book removeCopyWithBarcode:barcode];
    [self.copiesByBarcode removeObjectForKey:barcode];
    if ([book.copies count] == 0) {
        [self unindexWordsOfBook:book];
        [self.booksByISBN removeObjectForKey:book.isbn];
        [self notify:@"removed" book:book];
    } else {
        [self notify:@"copy-withdrawn" book:book];
    }
    return YES;
}

- (NSSet *)candidateISBNsFor:(NSString *)query
{
    NSArray *words = LBRTitleWords(query);
    if ([words count] == 0) {
        return [NSSet setWithArray:[self.booksByISBN allKeys]];
    }
    NSMutableSet *result = nil;
    for (NSString *word in words) {
        NSSet *isbns = self.isbnsByWord[word] ?: [NSSet set];
        if (result == nil) {
            result = [isbns mutableCopy];
        } else {
            [result intersectSet:isbns];
        }
    }
    return result;
}

- (NSArray *)searchFor:(NSString *)query sortedBy:(CatalogSort)sort
{
    NSMutableArray *matches = [NSMutableArray array];
    for (NSString *isbn in [self candidateISBNsFor:query]) {
        Book *book = self.booksByISBN[isbn];
        if ([book matchesQuery:query]) {
            [matches addObject:book];
        }
    }
    Book *exact = [self bookWithISBN:query];
    if (exact != nil && ![matches containsObject:exact]) {
        [matches insertObject:exact atIndex:0];
    }
    [matches sortUsingComparator:^NSComparisonResult(id left, id right) {
        switch (sort) {
        case CatalogSortYear:
            return [@([left year]) compare:@([right year])];
        case CatalogSortAvailability:
            return [@([[right lendableCopies] count]) compare:@([[left lendableCopies] count])];
        case CatalogSortTitle:
            break;
        }
        return [[left sortKey] compare:[right sortKey]];
    }];
    if ([matches count] > LBR_SEARCH_LIMIT) {
        return [matches subarrayWithRange:NSMakeRange(0, LBR_SEARCH_LIMIT)];
    }
    return matches;
}

- (NSArray *)booksOnShelf:(NSString *)shelf
{
    NSMutableOrderedSet *books = [NSMutableOrderedSet orderedSet];
    for (Copy *copy in [self.copiesByBarcode allValues]) {
        if ([copy.shelf isEqualToString:shelf] || [copy.shelf hasSuffix:shelf]) {
            [books addObject:copy.owner];
        }
    }
    return [books array];
}

- (NSUInteger)bookCount
{
    return [self.booksByISBN count];
}

- (NSUInteger)copyCount
{
    return [self.copiesByBarcode count];
}

@end

@interface Catalog (Import)
- (NSUInteger)importLines:(NSArray *)lines errors:(NSMutableArray *)errors;
@end

@implementation Catalog (Import)

// One book per line: ISBN|Title|Author;Author|Year|barcode@shelf,barcode@shelf
- (NSUInteger)importLines:(NSArray *)lines errors:(NSMutableArray *)errors
{
    NSUInteger imported = 0;
    NSUInteger number = 0;
    for (NSString *line in lines) {
        number++;
        NSString *trimmed = [line stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceCharacterSet]];
        if ([trimmed length] == 0 || [trimmed hasPrefix:@"#"]) {
            continue;
        }
        NSArray *fields = [trimmed componentsSeparatedByString:@"|"];
        if ([fields count] != 5) {
            [errors addObject:[NSString stringWithFormat:@"line %lu: expected 5 fields", (unsigned long)number]];
            continue;
        }
        NSError *error = nil;
        NSArray *authors = [fields[2] componentsSeparatedByString:@";"];
        Book *book = [self addBookWithISBN:fields[0]
                                     title:fields[1]
                                   authors:authors
                                      year:[fields[3] integerValue]
                                     error:&error];
        if (book == nil) {
            [errors addObject:[NSString stringWithFormat:@"line %lu: %@", (unsigned long)number,
                                                         [error localizedDescription]]];
            continue;
        }
        for (NSString *item in [fields[4] componentsSeparatedByString:@","]) {
            NSArray *parts = [item componentsSeparatedByString:@"@"];
            if ([parts count] == 2) {
                [self addCopyOfISBN:book.isbn barcode:parts[0] shelf:parts[1]];
            }
        }
        imported++;
    }
    return imported;
}

@end

@interface Catalog (Statistics)
- (NSDictionary *)copiesByCondition;
- (NSArray *)mostLentCopies:(NSUInteger)limit;
@end

@implementation Catalog (Statistics)

- (NSDictionary *)copiesByCondition
{
    NSMutableDictionary *counts = [NSMutableDictionary dictionary];
    for (Copy *copy in [self.copiesByBarcode allValues]) {
        NSString *name = LBRConditionName(copy.condition);
        counts[name] = @([counts[name] unsignedIntegerValue] + 1);
    }
    return counts;
}

- (NSArray *)mostLentCopies:(NSUInteger)limit
{
    NSArray *sorted = [[self.copiesByBarcode allValues] sortedArrayUsingComparator:^NSComparisonResult(id left, id right) {
        return [@([right timesLent]) compare:@([left timesLent])];
    }];
    return [sorted subarrayWithRange:NSMakeRange(0, MIN(limit, [sorted count]))];
}

@end
