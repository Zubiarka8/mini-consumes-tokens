//! A method's locals are `variable`s parented to it, as a C function's are:
//! its declarations, fast-enumeration `for … in` variables and `@catch`
//! parameters, first binding only. A block's locals are the method's.
//!
//! Its parameters (not a receiver) are `variable`s of it too, listed
//! before its locals.

// Test code: an unwrap()/expect() here means a broken test precondition, and
// panicking is the correct behavior — this is not production code parsing
// untrusted repo content.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_lang_objc::ObjcParser;

const SOURCE: &str = r#"@implementation Loader
- (NSString *)load:(NSString *)path {
    NSString *data = [self read:path];
    for (id item in self.items) {}
    for (NSString *name in self.names) {}
    @try {
        [self open:path];
    } @catch (NSException *error) {
        int code = 1;
    }
    void (^done)(void) = ^{
        int inBlock = 1;
    };
    return data;
}
@end

int helper(void) {
    int total = 0;
    return total;
}
"#;

fn row(name: &str, parent: &str) -> (String, String) {
    (name.to_string(), parent.to_string())
}

#[test]
fn a_methods_declarations_are_its_locals() {
    assert_eq!(
        mct_corpus::local_variables(&ObjcParser, "src/Loader.m", "Objective-C", SOURCE),
        [
            // Parameters of `load:`.
            row("path", "load:"),
            row("data", "load:"),
            row("item", "load:"),
            row("name", "load:"),
            row("error", "load:"),
            row("code", "load:"),
            row("done", "load:"),
            row("inBlock", "load:"),
            row("total", "helper"),
        ]
    );
}
