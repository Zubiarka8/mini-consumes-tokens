#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use mct_core::{ParsedFile, RelationKind};

use crate::JsTsParser;

fn parse(src: &str) -> ParsedFile {
    mct_corpus::parse_source(&JsTsParser, "src/report.js", "JS/TS", src)
}

/// Whether each call named `name` in `src` is external, in order.
fn external_calls(src: &str, name: &str) -> Vec<bool> {
    let parsed = parse(src);
    parsed
        .relations
        .iter()
        .enumerate()
        .filter(|(_, r)| r.kind == RelationKind::Calls && r.to_name == name)
        .map(|(i, _)| {
            parsed
                .relation_targets
                .iter()
                .any(|t| t.relation == i && t.external)
        })
        .collect()
}

#[test]
fn a_call_on_the_librarys_object_is_external() {
    for src in [
        "import _ from 'lodash';\n_.map(xs, f);\n",
        "import * as _ from 'lodash-es';\n_.map(xs, f);\n",
        "import _ from 'underscore';\n_.map(xs, f);\n",
        "const _ = require('lodash');\n_.map(xs, f);\n",
        // A `<script>` tag loaded it: nothing in the file binds `_`.
        "_.map(xs, f);\n",
    ] {
        assert_eq!(external_calls(src, "map"), [true], "{src}");
    }
}

#[test]
fn another_underscore_is_the_projects() {
    for src in [
        "import _ from './my-utils';\n_.map(xs, f);\n",
        "const _ = { map() {} };\n_.map(xs, f);\n",
        "const _ = require('./helpers');\n_.map(xs, f);\n",
        // A parameter named `_` is a second binding of the required name.
        "const _ = require('lodash');\nfunction g(_) { _.map(xs, f); }\n",
        // Not the library's object at all.
        "import R from 'lodash';\nconst o = {};\no.map(xs, f);\n",
    ] {
        assert_eq!(external_calls(src, "map"), [false], "{src}");
    }
}

#[test]
fn a_mixin_of_the_same_file_stays_the_projects() {
    let src = "import _ from 'lodash';\n\
               _.mixin({ capitalize(s) { return s; }, shout: (s) => s, trim });\n\
               _.capitalize('x');\n_.shout('y');\n_.trim('z');\n_.map(xs, f);\n";
    assert_eq!(external_calls(src, "capitalize"), [false]);
    assert_eq!(external_calls(src, "shout"), [false]);
    assert_eq!(external_calls(src, "trim"), [false]);
    assert_eq!(external_calls(src, "map"), [true]);
    // `mixin` itself is the library's.
    assert_eq!(external_calls(src, "mixin"), [true]);
}

#[test]
fn a_gsap_call_is_external() {
    for src in [
        "import { gsap } from 'gsap';\ngsap.to('.box', { x: 100 });\n",
        "import gsap from 'gsap';\ngsap.to('.box', { x: 100 });\n",
        "gsap.to('.box', { x: 100 });\n",
        "TweenMax.to('.box', 1, { x: 100 });\n",
    ] {
        assert_eq!(external_calls(src, "to"), [true], "{src}");
    }
    // A timeline is a value, not the library's object.
    let timeline =
        "import { gsap } from 'gsap';\nconst tl = gsap.timeline();\ntl.to('.box', {});\n";
    assert_eq!(external_calls(timeline, "timeline"), [true]);
    assert_eq!(external_calls(timeline, "to"), [false]);
    // `gsap` imported from elsewhere is the project's.
    assert_eq!(
        external_calls("import { gsap } from './anim';\ngsap.to('.box');\n", "to"),
        [false]
    );
    // GSAP has no `mixin`: its keys add no project name.
    let mixed = "gsap.mixin({ to() {} });\ngsap.to('.box');\n";
    assert_eq!(external_calls(mixed, "to"), [true]);
}

#[test]
fn a_modernizr_call_is_external() {
    let src = "Modernizr.addTest('webp', function () { return true; });\n\
               Modernizr.on('webp', function (ok) {});\n";
    assert_eq!(external_calls(src, "addTest"), [true]);
    assert_eq!(external_calls(src, "on"), [true]);
    assert_eq!(
        external_calls(
            "const Modernizr = require('modernizr');\nModernizr.build({}, done);\n",
            "build"
        ),
        [true]
    );
    // A project object of that name is the project's.
    assert_eq!(
        external_calls("const Modernizr = { on() {} };\nModernizr.on('x');\n", "on"),
        [false]
    );
}
