//! `LanguageParser` implementation for Java, via `tree-sitter-java`.
//!
//! Known limits: an anonymous class's methods (`new Runnable() { … }`)
//! attach to the enclosing type (an enum constant's body is the constant's,
//! since it has a name); a sealed type's
//! `permits` list is no relation (it names subtypes, not supertypes).

use mct_core::{
    LanguageParser, Location, ParseError, ParsedFile, RelationKind, RelationTarget, SourceFile,
    SymbolId, SymbolKind, SymbolRecord, SymbolRelation, MAX_TRAVERSAL_DEPTH,
};
use mct_tree_sitter::{find_child, first_error, location, module_location, Supertype};
use tree_sitter::{Node, Parser};

mod compat;
mod details;
mod http_routes;
mod jdk;
mod literals;
mod locals;
mod receivers;
mod tokens;
use receivers::Bindings;

pub use tokens::JavaTokenSource;

pub struct JavaParser;

impl LanguageParser for JavaParser {
    fn language_id(&self) -> &'static str {
        "java"
    }

    fn file_extensions(&self) -> &'static [&'static str] {
        &["java"]
    }

    fn parse(&self, file: &SourceFile) -> Result<ParsedFile, ParseError> {
        let mut parser = Parser::new();
        #[allow(clippy::expect_used)]
        // SAFETY: `tree_sitter_java::LANGUAGE` is a statically linked grammar
        // compiled into this binary; `set_language` only fails on an ABI
        // mismatch between the grammar and this `tree-sitter` version, which
        // Cargo.lock pins at build time — it never depends on the content of
        // an indexed repo.
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .expect("tree-sitter-java grammar is statically valid");

        let tree = parser
            .parse(&file.contents, None)
            .ok_or_else(|| ParseError::Syntax {
                path: file.relative_path.clone(),
                line: 1,
                message: "tree-sitter produced no parse tree".to_string(),
            })?;

        // A file the grammar rejects over valid syntax it lacks gets a second
        // try with that syntax blanked in place (see `compat`).
        let retried = tree
            .root_node()
            .has_error()
            .then(|| compat::readable(&file.contents))
            .flatten()
            .and_then(|readable| parser.parse(readable, None))
            .filter(|tree| !tree.root_node().has_error());
        let tree = retried.unwrap_or(tree);

        let root = tree.root_node();
        if root.has_error() {
            let error_node = first_error(root).unwrap_or(root);
            return Err(ParseError::Syntax {
                path: file.relative_path.clone(),
                line: error_node.start_position().row as u32 + 1,
                message: "syntax error".to_string(),
            });
        }

        let module_name = module_name_for(&file.relative_path);
        let mut walker = Walker::new(&file.contents);
        walker.jdk = jdk::JdkImports::of(root, &file.contents);
        let module_id =
            walker.push_symbol(module_name, SymbolKind::Module, module_location(root), None);
        // `package a.b;` — one Module symbol per file spanning it, not
        // deduplicated across files, as Kotlin's package header does.
        let package = find_child(root, "package_declaration")
            .and_then(|p| p.named_child(0))
            .map(|p| jdk::plain_path(text(p, &file.contents)));
        let package = package.map(|name| {
            let id = walker.push_symbol(
                name.clone(),
                SymbolKind::Module,
                module_location(root),
                None,
            );
            (id, name)
        });
        // `module com.example.app { … }` of a `module-info.java`: the Java
        // module is a `module` symbol spanning the file, as a package is.
        if let Some(name) =
            find_child(root, "module_declaration").and_then(|m| m.child_by_field_name("name"))
        {
            walker.push_symbol(
                text(name, &file.contents).to_string(),
                SymbolKind::Module,
                module_location(root),
                None,
            );
        }
        walker.visit_children(root, module_id, None, 0);
        let mut parsed = walker.finish();
        parsed.literals = literals::collect(root, &file.contents);
        mct_core::add_qualified_aliases(&mut parsed, "");
        if let Some((id, package)) = package {
            let is_type = |kind| {
                matches!(
                    kind,
                    SymbolKind::Class | SymbolKind::Interface | SymbolKind::Enum
                )
            };
            let types: std::collections::HashSet<SymbolId> = parsed
                .symbols
                .iter()
                .filter(|s| is_type(s.kind))
                .map(|s| s.id)
                .collect();
            let aliases = parsed.symbol_aliases.iter();
            let types = aliases
                .filter(|a| types.contains(&a.symbol))
                .map(|a| a.name.as_str());
            let names = jdk::module_names(&package, types);
            parsed.symbol_aliases.extend(
                names
                    .into_iter()
                    .map(|name| mct_core::SymbolAlias { symbol: id, name }),
            );
        }
        Ok(parsed)
    }
}

fn module_name_for(relative_path: &str) -> String {
    relative_path
        .rsplit('/')
        .next()
        .unwrap_or(relative_path)
        .trim_end_matches(".java")
        .to_string()
}

/// A type whose body declares a method the `java` launcher can start
/// (JLS §12.1.4, JEP 512): `void main(String[] args)`, `void main(String...
/// args)` or `void main()`, static or not. Nothing in the source calls it,
/// so the type is a possible entry point, never a proven one: the build
/// names the main class.
fn main_hint(type_node: Node, id: SymbolId, source: &str) -> Option<mct_core::EntryPointHint> {
    let body = type_node.child_by_field_name("body")?;
    // An enum's methods sit in its `enum_body_declarations`.
    let members = find_child(body, "enum_body_declarations").unwrap_or(body);
    let mut cursor = members.walk();
    let has_main = members
        .named_children(&mut cursor)
        .any(|member| is_launcher_main(member, source));
    has_main.then(|| mct_core::EntryPointHint {
        symbol: id,
        framework: "java".to_string(),
        rule: "main-method".to_string(),
        evidence: "void main method of this type".to_string(),
        requires: None,
    })
}

fn is_launcher_main(member: Node, source: &str) -> bool {
    if member.kind() != "method_declaration"
        || member
            .child_by_field_name("name")
            .is_none_or(|name| text(name, source) != "main")
        || member
            .child_by_field_name("type")
            .is_none_or(|ty| ty.kind() != "void_type")
    {
        return false;
    }
    let Some(parameters) = member.child_by_field_name("parameters") else {
        return false;
    };
    let mut cursor = parameters.walk();
    let params: Vec<Node> = parameters.named_children(&mut cursor).collect();
    match params.as_slice() {
        [] => true,
        [param] => is_string_array(*param, source),
        _ => false,
    }
}

/// `String[] a`, `String a[]`, `String... a` (or `java.lang.String`).
fn is_string_array(param: Node, source: &str) -> bool {
    let is_string = |ty: &str| matches!(ty, "String" | "java.lang.String");
    match param.kind() {
        "formal_parameter" => {
            let Some(ty) = param.child_by_field_name("type") else {
                return false;
            };
            let ty: String = text(ty, source).split_whitespace().collect();
            match ty.strip_suffix("[]") {
                Some(element) => is_string(element),
                None => is_string(&ty) && find_child(param, "dimensions").is_some(),
            }
        }
        "spread_parameter" => {
            let mut cursor = param.walk();
            let element = param
                .named_children(&mut cursor)
                .find(|c| matches!(c.kind(), "type_identifier" | "scoped_type_identifier"));
            element.is_some_and(|ty| is_string(text(ty, source)))
        }
        _ => false,
    }
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

#[derive(Default)]
struct Walker<'a> {
    source: &'a str,
    symbols: Vec<SymbolRecord>,
    relations: Vec<SymbolRelation>,
    relation_targets: Vec<RelationTarget>,
    next_id: SymbolId,
    /// Declared types of the enclosing method's names (see `receivers`).
    locals: Bindings,
    /// Declared types of each enclosing type's fields, innermost last.
    fields: Vec<Bindings>,
    /// Names of the enclosing types, innermost last.
    types: Vec<String>,
    /// Type variables in scope, which never qualify a call.
    generics: Vec<String>,
    /// Declaration details of the symbols recorded so far (ADR-034).
    details: Vec<mct_core::SymbolDetail>,
    /// Direct supertypes of each enclosing type body, innermost last: what
    /// an `@Override` method there can override (D8).
    supertypes: Vec<Vec<Supertype>>,
    /// Type names that a single-type JDK import binds in this file (D9).
    jdk: jdk::JdkImports,
    /// Members this file imports statically one by one
    /// (`import static a.Fmt.render;`), by name: `(type, package segment,
    /// is the JDK's)`. A name two such imports bind is an empty entry.
    static_imports: std::collections::HashMap<String, (String, String, bool)>,
    /// Bare calls of a statically imported name: `(index in
    /// `relation_targets`, name)`, decided in `finish` once every
    /// declaration of the file is known.
    static_calls: Vec<(usize, String)>,
    /// Types declaring the launcher's `main` method (see `main_hint`).
    entry_points: Vec<mct_core::EntryPointHint>,
    /// HTTP endpoints this file declares or uses (see `http_routes`).
    join_points: Vec<mct_core::JoinPoint>,
    spring: bool,
    jaxrs: bool,
    retrofit: bool,
}

impl<'a> Walker<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            spring: http_routes::mentions_spring(source),
            jaxrs: http_routes::mentions_jaxrs(source),
            retrofit: http_routes::mentions_retrofit(source),
            ..Self::default()
        }
    }

    fn push_symbol(
        &mut self,
        name: String,
        kind: SymbolKind,
        location: Location,
        parent: Option<String>,
    ) -> SymbolId {
        mct_tree_sitter::push_symbol(
            &mut self.symbols,
            &mut self.next_id,
            name,
            kind,
            location,
            parent,
        )
    }

    fn push_relation(
        &mut self,
        from: SymbolId,
        kind: RelationKind,
        to_name: String,
        loc: Location,
    ) {
        mct_tree_sitter::push_relation(&mut self.relations, from, kind, to_name, loc);
    }

    /// `relation` from `from` to the type `type_id` names (a supertype or
    /// an annotation type), which can only be a type of `target_kind`:
    /// never a constructor or method spelled like it.
    fn push_type_relation(
        &mut self,
        from: SymbolId,
        relation: RelationKind,
        target_kind: SymbolKind,
        type_id: Node,
    ) {
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            kind: Some(target_kind),
            target_module: self.package_of(type_id),
            ..Default::default()
        });
        self.push_relation(
            from,
            relation,
            text(type_id, self.source).to_string(),
            location(type_id),
        );
    }

    /// `type_id` names a type in a declaration or an expression: a
    /// `references` relation from `owner`. A type parameter, the type of a
    /// `new` (already a call), a supertype (already `extends`/`implements`)
    /// and a qualifier of a scoped name record nothing. A type a
    /// single-type import binds to the JDK is external (D9).
    fn push_type_use(&mut self, type_id: Node, owner: SymbolId) {
        let name = text(type_id, self.source);
        if is_declaration_or_covered_position(type_id)
            || is_type_parameter(type_id, name, self.source)
        {
            return;
        }
        self.push_type_reference(type_id, owner);
    }

    /// A `references` relation from `owner` to the type `name` names. The
    /// target is never a method: a constructor shares the type's name.
    fn push_type_reference(&mut self, name: Node, owner: SymbolId) {
        let external = self.names_jdk_type(name);
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            top_level: !external,
            target_module: self.package_of(name).filter(|_| !external),
            external,
            ..Default::default()
        });
        self.push_relation(
            owner,
            RelationKind::References,
            text(name, self.source).to_string(),
            location(name),
        );
    }

    /// `name` is written alone and a single-type import binds it to the JDK.
    fn names_jdk_type(&self, name: Node) -> bool {
        self.jdk.is_jdk(text(name, self.source))
            && written_qualifier(name, self.source).is_some_and(str::is_empty)
    }

    /// A type around the current node may inherit member types, which hide
    /// the ones of its package.
    fn inherits_types(&self) -> bool {
        self.supertypes.iter().flatten().any(|s| !s.external)
    }

    /// The package of the type `name` names, when the source proves it: the
    /// one written before it, or the one its bare name is bound to.
    fn package_of(&self, name: Node) -> Option<String> {
        let qualifier = written_qualifier(name, self.source)?;
        if qualifier.is_empty() {
            let name = text(name, self.source);
            return self
                .jdk
                .package(name, self.inherits_types())
                .map(str::to_string);
        }
        // `Outer.Item`: `Outer` may inherit `Item` from another package.
        let package = jdk::plain_path(qualifier);
        package
            .split('.')
            .all(|s| !s.starts_with(char::is_uppercase))
            .then_some(package)
    }

    /// The package of a receiver's type, known by its last name.
    fn package_of_qualifier(&self, object: Option<Node>, qualifier: &str) -> Option<String> {
        if let Some(object) = object.filter(|o| self.names_a_type(*o)) {
            return self.package_of(object.child_by_field_name("field")?);
        }
        self.jdk
            .package_of_last(qualifier, self.inherits_types())
            .map(str::to_string)
    }

    /// `object` is the qualifier of a member (`Util` in `Util.run()`,
    /// `Util.LIMIT` and `Util::run`): a use of the type it names, if it names
    /// one. A type naming itself is not a use, nor is a JDK type worth a row.
    fn push_qualifier_use(&mut self, object: Node, owner: SymbolId) {
        let name = match object.kind() {
            "identifier" if self.declared_type(text(object, self.source)).is_none() => object,
            "field_access" if self.names_a_type(object) => {
                match object.child_by_field_name("field") {
                    Some(field) => field,
                    None => return,
                }
            }
            _ => return,
        };
        let written = text(name, self.source);
        let Some(qualifier) = written_qualifier(name, self.source) else {
            return;
        };
        if !written.starts_with(char::is_uppercase)
            || self.types.iter().any(|t| t == written)
            || self.names_jdk_type(name)
            || qualifier.starts_with("java.")
            || qualifier.starts_with("javax.")
        {
            return;
        }
        let outer = qualifier
            .rsplit('.')
            .next()
            .map(str::trim)
            .filter(|o| o.starts_with(char::is_uppercase));
        if let Some(outer) = outer {
            // `Outer.Inner.run()` or `Color.RED.name()`: a member of `Outer`.
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                qualifier: Some(outer.to_string()),
                ..Default::default()
            });
            self.push_relation(
                owner,
                RelationKind::References,
                written.to_string(),
                location(name),
            );
            return;
        }
        // `LIMIT.get()`: an inherited or statically imported constant, unless
        // the file knows a type of that name (`URI`).
        let constant = !written.contains(char::is_lowercase) && !self.jdk.names_type(written);
        if qualifier.is_empty() && (constant || self.jdk.is_unproven(written)) {
            return;
        }
        self.push_type_reference(name, owner);
    }

    /// `Rec` of the pattern `Rec(int v)` or `Out.Rec(int v)`. The tree may
    /// lack the qualifier (see `compat`), so it is read from the source.
    fn push_record_pattern(&mut self, name: Node, owner: SymbolId) {
        let written = text(name, self.source).to_string();
        let outer = written_qualifier(name, self.source)
            .and_then(|q| q.rsplit('.').next())
            .map(str::trim)
            .filter(|o| o.starts_with(char::is_uppercase))
            .map(str::to_string);
        let Some(outer) = outer else {
            self.push_type_reference(name, owner);
            return;
        };
        for (to, qualifier) in [(outer.clone(), None), (written, Some(outer))] {
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                qualifier,
                top_level: true,
                ..Default::default()
            });
            self.push_relation(owner, RelationKind::References, to, location(name));
        }
    }

    /// A `references` relation from `from` to the annotation type each
    /// annotation on `declaration` names (JLS §9.7): `Audited` for `@Audited`
    /// or `@shop.meta.Audited(…)`. Annotation types are indexed as
    /// interfaces, so a same-named method or class is never the target.
    fn push_annotations(&mut self, declaration: Node, from: SymbolId) {
        let Some(modifiers) = find_child(declaration, "modifiers") else {
            return;
        };
        let mut cursor = modifiers.walk();
        let annotations: Vec<Node> = modifiers
            .children(&mut cursor)
            .filter(|m| matches!(m.kind(), "marker_annotation" | "annotation"))
            .collect();
        for annotation in annotations {
            self.push_annotation(annotation, from, 0);
        }
    }

    /// One annotation, and the types its arguments name (`Kind.class`).
    fn push_annotation(&mut self, annotation: Node, from: SymbolId, depth: u32) {
        if let Some(name) = annotation
            .child_by_field_name("name")
            .and_then(last_identifier)
        {
            self.push_type_relation(from, RelationKind::References, SymbolKind::Interface, name);
        }
        if let Some(arguments) = annotation.child_by_field_name("arguments") {
            self.visit_children(arguments, from, None, depth);
        }
    }

    /// Each component of `record R(T a, U b)` declares an implicit accessor
    /// method `a()` (JLS §8.10.3), indexed as a `method` of `R` at the
    /// component. A component whose accessor the body declares explicitly
    /// (a method of that name with no parameters) is skipped, since that
    /// declaration is indexed on its own.
    fn push_record_accessors(&mut self, record: Node, record_name: &str) {
        let Some(params) = record.child_by_field_name("parameters") else {
            return;
        };
        let mut explicit = Vec::new();
        if let Some(body) = record.child_by_field_name("body") {
            let mut cursor = body.walk();
            for member in body.named_children(&mut cursor) {
                let takes_none = member
                    .child_by_field_name("parameters")
                    .is_some_and(|p| p.named_child_count() == 0);
                if member.kind() == "method_declaration" && takes_none {
                    if let Some(n) = member.child_by_field_name("name") {
                        explicit.push(text(n, self.source));
                    }
                }
            }
        }
        let mut cursor = params.walk();
        for param in params.named_children(&mut cursor) {
            if param.kind() != "formal_parameter" {
                continue;
            }
            let Some(name_node) = param.child_by_field_name("name") else {
                continue;
            };
            let name = text(name_node, self.source);
            if !explicit.contains(&name) {
                self.push_symbol(
                    name.to_string(),
                    SymbolKind::Method,
                    location(param),
                    Some(record_name.to_string()),
                );
            }
        }
    }

    fn scan_locals(&self, node: Node) -> Bindings {
        let mut map = Bindings::new();
        receivers::locals(node, self.source, &self.generics, &mut map, 0);
        map
    }

    /// The declared type of a name the current method can see: its locals
    /// shadow the innermost type's fields. `None` when not provable.
    fn declared_type(&self, name: &str) -> Option<Option<String>> {
        self.locals
            .get(name)
            .or_else(|| self.fields.last().and_then(|f| f.get(name)))
            .cloned()
    }

    /// `a.b.C` read as a type name: only identifiers, the last capitalized,
    /// and the first not a variable the current method can see.
    fn names_a_type(&self, chain: Node) -> bool {
        let Some(last) = chain.child_by_field_name("field") else {
            return false;
        };
        if last.kind() != "identifier" || !text(last, self.source).starts_with(char::is_uppercase) {
            return false;
        }
        let mut head = chain;
        while head.kind() == "field_access" {
            match head.child_by_field_name("object") {
                Some(object) => head = object,
                None => return false,
            }
        }
        head.kind() == "identifier" && self.declared_type(text(head, self.source)).is_none()
    }

    /// `(qualifier, member)` for a call on `object`: its declared type, a
    /// type name for a static call (`Money.of()`), or a member call whose
    /// receiver type is not proven. `this.m()` and `super.m()` are left as
    /// bare calls, since the method may be inherited.
    fn receiver(&self, object: Node) -> (Option<String>, bool) {
        let typed = |ty: Option<String>| {
            let member = ty.is_none();
            (ty, member)
        };
        match object.kind() {
            "this" | "super" => (None, false),
            "identifier" => {
                let name = text(object, self.source);
                match self.declared_type(name) {
                    Some(ty) => typed(ty),
                    // Not a variable in scope: by Java's naming convention
                    // a capitalized name is a type. A misread inherited
                    // constant qualifies by a type that declares nothing,
                    // so the call stays unresolved, never wrong.
                    None if name.starts_with(char::is_uppercase) => (Some(name.to_string()), false),
                    None => (None, true),
                }
            }
            "field_access" => {
                let on_this = object
                    .child_by_field_name("object")
                    .is_some_and(|o| o.kind() == "this");
                let field = object.child_by_field_name("field");
                match (on_this, field) {
                    (true, Some(field)) => typed(
                        self.fields
                            .last()
                            .and_then(|f| f.get(text(field, self.source)))
                            .cloned()
                            .flatten(),
                    ),
                    // `Outer.Inner.m()` or `pkg.Outer.Inner.m()`: a chain of
                    // names whose first one is no variable in scope, ending
                    // in a capitalized name, is a nested type.
                    (false, Some(field)) if self.names_a_type(object) => {
                        (Some(text(field, self.source).to_string()), false)
                    }
                    _ => (None, true),
                }
            }
            _ => (None, true),
        }
    }

    /// `owner` is the innermost enclosing method/module (calls/imports
    /// attach to it); `type_name` is the innermost enclosing
    /// class/interface/enum name, used as the `parent` of members declared
    /// directly inside it. Each `method_declaration` — including every
    /// overload — gets its own `SymbolRecord` row (same name, same parent,
    /// different location), so overloads are never collapsed into one
    /// symbol; `find_symbol` naturally returns all of them.
    fn visit_children(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, owner, type_name, depth + 1);
        }
    }

    fn visit(&mut self, node: Node, owner: SymbolId, type_name: Option<&str>, depth: u32) {
        if depth >= MAX_TRAVERSAL_DEPTH {
            return;
        }
        match node.kind() {
            "class_declaration"
            | "record_declaration"
            | "interface_declaration"
            | "annotation_type_declaration"
            | "enum_declaration" => {
                let kind = match node.kind() {
                    "class_declaration" | "record_declaration" => SymbolKind::Class,
                    "interface_declaration" | "annotation_type_declaration" => {
                        SymbolKind::Interface
                    }
                    _ => SymbolKind::Enum,
                };
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name.clone(),
                    kind,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::type_detail(node, id, self.source));
                if let Some(hint) = main_hint(node, id, self.source) {
                    self.entry_points.push(hint);
                }
                self.push_annotations(node, id);

                // JLS §8.1.4, §8.1.5, §9.1.3: a class extends a class,
                // implements interfaces, and an interface extends interfaces.
                let supertypes = [
                    (
                        node.child_by_field_name("superclass"),
                        RelationKind::Extends,
                        SymbolKind::Class,
                    ),
                    (
                        node.child_by_field_name("interfaces"),
                        RelationKind::Implements,
                        SymbolKind::Interface,
                    ),
                    (
                        find_child(node, "extends_interfaces"),
                        RelationKind::Extends,
                        SymbolKind::Interface,
                    ),
                ];
                for (clause, relation, target_kind) in supertypes {
                    for type_id in clause.map(find_type_identifiers).unwrap_or_default() {
                        self.push_type_relation(id, relation, target_kind, type_id);
                    }
                }
                // The type arguments of a supertype (`extends Base<Row>`).
                for clause in ["superclass", "interfaces"] {
                    if let Some(clause) = node.child_by_field_name(clause) {
                        self.visit_children(clause, id, type_name, depth + 1);
                    }
                }
                if let Some(clause) = find_child(node, "extends_interfaces") {
                    self.visit_children(clause, id, type_name, depth + 1);
                }
                if node.kind() == "record_declaration" {
                    self.push_record_accessors(node, &name);
                    if let Some(components) = node.child_by_field_name("parameters") {
                        self.visit_children(components, id, type_name, depth + 1);
                    }
                }
                if let Some(bounds) = node.child_by_field_name("type_parameters") {
                    self.visit_children(bounds, id, type_name, depth + 1);
                }
                self.supertypes.push(self.direct_supertypes(node));
                let generics_len = self.generics.len();
                self.generics
                    .extend(receivers::type_parameters(node, self.source));
                self.fields
                    .push(receivers::fields(node, self.source, &self.generics));
                self.types.push(name.clone());
                let outer_locals = std::mem::take(&mut self.locals);
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, owner, Some(&name), depth + 1);
                }
                self.locals = outer_locals;
                self.fields.pop();
                self.types.pop();
                self.supertypes.pop();
                self.generics.truncate(generics_len);
            }
            "enum_constant" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let constant = self.push_symbol(
                    name.clone(),
                    SymbolKind::Field,
                    location(node),
                    type_name.map(str::to_string),
                );
                // `FIRST(make())`: the arguments run with the constant.
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.visit_children(arguments, constant, type_name, depth + 1);
                }
                // `NEW { Set<State> next() { … } }`: the constant's body is
                // its own subclass of the enum (javac's `State$1`), so its
                // methods have the constant as their parent and the enum as
                // their supertype. Their override of `State.next` then has
                // one candidate, the enum's own method, never themselves.
                if let Some(body) = node.child_by_field_name("body") {
                    self.supertypes.push(
                        type_name
                            .map(|enum_name| Supertype {
                                name: enum_name.to_string(),
                                external: false,
                            })
                            .into_iter()
                            .collect(),
                    );
                    self.visit_children(body, owner, Some(&name), depth + 1);
                    self.supertypes.pop();
                }
            }
            // A record's compact constructor (`public Point { … }`) is its
            // constructor: it has a name and a body, and no parameter list
            // of its own.
            "method_declaration"
            | "constructor_declaration"
            | "compact_constructor_declaration" => {
                let name = node
                    .child_by_field_name("name")
                    .map(|n| text(n, self.source).to_string())
                    .unwrap_or_default();
                let id = self.push_symbol(
                    name,
                    SymbolKind::Method,
                    location(node),
                    type_name.map(str::to_string),
                );
                self.details
                    .push(details::method_detail(node, id, self.source));
                let params: Vec<Node> =
                    node.child_by_field_name("parameters").into_iter().collect();
                mct_tree_sitter::push_parameters(
                    &mut self.symbols,
                    &mut self.next_id,
                    &self.details,
                    &params,
                    self.source,
                    id,
                );
                if let Some(body) = node.child_by_field_name("body") {
                    mct_tree_sitter::push_locals(
                        &mut self.symbols,
                        &mut self.next_id,
                        body,
                        self.source,
                        &locals::GRAMMAR,
                        id,
                        &Default::default(),
                    );
                }
                self.push_annotations(node, id);
                if self.spring && node.kind() == "method_declaration" {
                    self.join_points
                        .extend(http_routes::declarations(node, self.source, id));
                }
                if self.jaxrs && node.kind() == "method_declaration" {
                    self.join_points
                        .extend(http_routes::jaxrs_declaration(node, self.source, id));
                }
                if self.retrofit && node.kind() == "method_declaration" {
                    self.join_points
                        .extend(http_routes::retrofit_use(node, self.source, id));
                }
                if node.kind() == "method_declaration" && has_override_annotation(node, self.source)
                {
                    self.push_overrides(node, id);
                }
                let generics_len = self.generics.len();
                self.generics
                    .extend(receivers::type_parameters(node, self.source));
                let scanned = self.scan_locals(node);
                let outer_locals = std::mem::replace(&mut self.locals, scanned);
                if let Some(bounds) = node.child_by_field_name("type_parameters") {
                    self.visit_children(bounds, id, type_name, depth + 1);
                }
                // The return type and the `throws` clause name types too.
                if let Some(returned) = node.child_by_field_name("type") {
                    self.visit(returned, id, type_name, depth + 1);
                }
                if let Some(throws) = find_child(node, "throws") {
                    self.visit_children(throws, id, type_name, depth + 1);
                }
                if let Some(params) = node.child_by_field_name("parameters") {
                    self.visit_children(params, id, type_name, depth + 1);
                }
                if let Some(body) = node.child_by_field_name("body") {
                    self.visit_children(body, id, type_name, depth + 1);
                }
                self.locals = outer_locals;
                self.generics.truncate(generics_len);
            }
            // An interface's fields are `constant_declaration`s, implicitly
            // `public static final` (JLS §9.3); a class's `static final`
            // field is a constant too.
            "field_declaration" | "constant_declaration" => {
                let kind = if node.kind() == "constant_declaration" || is_static_final(node) {
                    SymbolKind::Constant
                } else {
                    SymbolKind::Field
                };
                let mut cursor = node.walk();
                let mut typed = false;
                for declarator in node.children(&mut cursor) {
                    if declarator.kind() == "variable_declarator" {
                        if let Some(name_node) = declarator.child_by_field_name("name") {
                            let id = self.push_symbol(
                                text(name_node, self.source).to_string(),
                                kind,
                                location(declarator),
                                type_name.map(str::to_string),
                            );
                            self.details.push(details::field_detail(
                                node,
                                declarator,
                                id,
                                self.source,
                            ));
                            self.push_annotations(node, id);
                            // The field's type is named once, whatever the
                            // number of declarators.
                            if !typed {
                                typed = true;
                                if let Some(ty) = node.child_by_field_name("type") {
                                    self.visit(ty, id, type_name, depth + 1);
                                }
                            }
                        }
                        // The initializer runs like an initializer block:
                        // its calls and anonymous classes are the type's.
                        if let Some(value) = declarator.child_by_field_name("value") {
                            let scanned = self.scan_locals(value);
                            let outer_locals = std::mem::replace(&mut self.locals, scanned);
                            self.visit(value, owner, type_name, depth + 1);
                            self.locals = outer_locals;
                        }
                    }
                }
            }
            // `requires java.sql;` imports another Java module: a JDK one
            // (`java.*`, `jdk.*`) is external, any other resolves by name to
            // that module's declaration. `exports` and `opens` name
            // packages and record nothing.
            "requires_module_directive" => {
                if let Some(module) = node.child_by_field_name("module") {
                    let name = text(module, self.source).to_string();
                    let external = name.starts_with("java.") || name.starts_with("jdk.");
                    let relation = self.relations.len();
                    self.push_relation(owner, RelationKind::Imports, name, location(node));
                    self.relation_targets.push(RelationTarget {
                        relation,
                        kind: Some(SymbolKind::Module),
                        external,
                        ..Default::default()
                    });
                }
            }
            // A type named in a declaration or an expression: `Config config`,
            // `List<Row>`, `(Out) x`, `x instanceof Marker`.
            "type_identifier" => self.push_type_use(node, owner),
            // An annotation on a parameter, a local or a type use.
            "marker_annotation" | "annotation" => self.push_annotation(node, owner, depth + 1),
            // `case Rec(int v)`: a generic one (`Rec<T>(…)`) holds a
            // `type_identifier`.
            "record_pattern" => {
                if let Some(name) = node.named_child(0).filter(|n| n.kind() == "identifier") {
                    self.push_record_pattern(name, owner);
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            // `Util.LIMIT` uses `Util`.
            "field_access" => {
                if let Some(object) = node.child_by_field_name("object") {
                    self.push_qualifier_use(object, owner);
                    self.visit(object, owner, type_name, depth + 1);
                }
            }
            // `Kind.class` names the type `Kind`.
            "class_literal" => {
                if let Some(name) = node.named_child(0).filter(|n| n.kind() == "identifier") {
                    self.push_type_use(name, owner);
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            "import_declaration" => {
                if let Some(path) = node.named_child(0) {
                    self.push_type_import(owner, text(path, self.source), location(node));
                    if node
                        .children(&mut node.walk())
                        .any(|c| c.kind() == "static")
                    {
                        self.note_static_import(text(path, self.source));
                    }
                    if let Some(last) = last_identifier(path) {
                        self.pin_import(owner, node, path, location(node));
                        self.push_relation(
                            owner,
                            RelationKind::Imports,
                            text(last, self.source).to_string(),
                            location(node),
                        );
                    }
                }
            }
            "method_invocation" => {
                if self.spring {
                    self.join_points
                        .extend(http_routes::use_of(node, owner, self.source));
                }
                if let Some(name_node) = node.child_by_field_name("name") {
                    // Java can't invoke a field or a variable (a lambda is
                    // called as `f.apply()`), so the target is a method.
                    let (qualifier, member) = node
                        .child_by_field_name("object")
                        .map_or((None, false), |object| self.receiver(object));
                    // A receiver typed by a JDK import can only be the JDK's
                    // (D9): the single-type import shadows the package's own
                    // types, so no repository method is the target.
                    let external = qualifier.as_deref().is_some_and(|q| self.jdk.is_jdk(q));
                    let name = text(name_node, self.source);
                    if node.child_by_field_name("object").is_none()
                        && self.static_imports.contains_key(name)
                        && !inherits_members(node)
                    {
                        self.static_calls
                            .push((self.relation_targets.len(), name.to_string()));
                    }
                    let target_module = qualifier.as_deref().filter(|_| !external).and_then(|q| {
                        self.package_of_qualifier(node.child_by_field_name("object"), q)
                    });
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        kind: Some(SymbolKind::Method),
                        target_module,
                        qualifier: if external { None } else { qualifier },
                        member: member && !external,
                        external,
                        ..Default::default()
                    });
                    // location(name_node), not location(node): a chained call
                    // (`a.f(x).f(y)`) has its outer and inner method_invocation
                    // both start at `a`, which would make two same-named
                    // chained calls collide into one indistinguishable row.
                    self.push_relation(
                        owner,
                        RelationKind::Calls,
                        text(name_node, self.source).to_string(),
                        location(name_node),
                    );
                }
                if let Some(object) = node.child_by_field_name("object") {
                    self.push_qualifier_use(object, owner);
                    self.visit(object, owner, type_name, depth + 1);
                }
                if let Some(types) = node.child_by_field_name("type_arguments") {
                    self.visit_children(types, owner, type_name, depth + 1);
                }
                if let Some(arguments) = node.child_by_field_name("arguments") {
                    self.visit_children(arguments, owner, type_name, depth + 1);
                }
            }
            // `Cart::size`, `this::total`, `list::add`: the method named after
            // `::` is referenced. `Cart::new` names a constructor, which the
            // type use already covers.
            "method_reference" => {
                let mut cursor = node.walk();
                let named: Vec<Node> = node.named_children(&mut cursor).collect();
                let name = named
                    .last()
                    .filter(|n| n.kind() == "identifier" && named.len() > 1);
                if let (Some(name), Some(object)) = (name, named.first()) {
                    let (qualifier, member) = self.receiver(*object);
                    let target_module = qualifier
                        .as_deref()
                        .and_then(|q| self.package_of_qualifier(Some(*object), q));
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        target_module,
                        kind: Some(SymbolKind::Method),
                        qualifier,
                        member,
                        ..Default::default()
                    });
                    self.push_relation(
                        owner,
                        RelationKind::References,
                        text(*name, self.source).to_string(),
                        location(*name),
                    );
                }
                if let Some(object) = named.first() {
                    self.push_qualifier_use(*object, owner);
                    self.visit(*object, owner, type_name, depth + 1);
                }
            }
            "object_creation_expression" => {
                // `new Foo(…)` calls Foo's constructor: a call to the type's
                // name (`HashMap` for `new java.util.HashMap<K, V>()`).
                if let Some(type_id) = node
                    .child_by_field_name("type")
                    .and_then(|t| find_type_identifiers(t).into_iter().next())
                {
                    // `new HashMap<>()` under `import java.util.HashMap;`
                    // can only build the JDK's type (D9). A qualified name
                    // (`new java.util.ArrayList<>()`) is left to resolution.
                    let external = self.names_jdk_type(type_id);
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        target_module: self.package_of(type_id).filter(|_| !external),
                        external,
                        ..Default::default()
                    });
                    self.push_relation(
                        owner,
                        RelationKind::Calls,
                        text(type_id, self.source).to_string(),
                        location(type_id),
                    );
                }
                // `new T() { … }` is an anonymous subclass of `T`: its one
                // direct supertype.
                let anonymous = find_child(node, "class_body").is_some();
                if anonymous {
                    let supertype = node
                        .child_by_field_name("type")
                        .and_then(|t| find_type_identifiers(t).into_iter().next())
                        .map(|t| Supertype {
                            name: text(t, self.source).to_string(),
                            external: false,
                        });
                    self.supertypes.push(supertype.into_iter().collect());
                }
                self.visit_children(node, owner, type_name, depth + 1);
                if anonymous {
                    self.supertypes.pop();
                }
            }
            // `this(…)` / `super(…)` call a constructor of the enclosing class
            // or of its superclass: a method named after it, declared in it.
            "explicit_constructor_invocation" => {
                let target = match node.child_by_field_name("constructor").map(|c| c.kind()) {
                    Some("this") => type_name.map(|t| (t.to_string(), false)),
                    Some("super") => self.superclass_of_enclosing(node),
                    _ => None,
                };
                // The target is a constructor, declared in that class.
                if let Some((name, external)) = target {
                    self.relation_targets.push(RelationTarget {
                        relation: self.relations.len(),
                        target_module: self
                            .jdk
                            .package_of_last(&name, self.inherits_types())
                            .filter(|_| !external)
                            .map(str::to_string),
                        qualifier: (!external).then(|| name.clone()),
                        kind: (!external).then_some(SymbolKind::Method),
                        external,
                        ..Default::default()
                    });
                    self.push_relation(owner, RelationKind::Calls, name, location(node));
                }
                self.visit_children(node, owner, type_name, depth + 1);
            }
            // An initializer block has its own locals, like a method body.
            "static_initializer" | "block"
                if node.kind() == "static_initializer"
                    || node.parent().is_some_and(|p| p.kind() == "class_body") =>
            {
                let scanned = self.scan_locals(node);
                let outer_locals = std::mem::replace(&mut self.locals, scanned);
                self.visit_children(node, owner, type_name, depth + 1);
                self.locals = outer_locals;
            }
            _ => self.visit_children(node, owner, type_name, depth + 1),
        }
    }

    /// The superclass of the class declaration around `node` and whether it
    /// is outside the repository: `Basket` for `extends store.Basket<T>`,
    /// `Object` (external) with no `extends`, external for a name bound by
    /// a single-type JDK import. `None` outside a class declaration.
    fn superclass_of_enclosing(&self, node: Node) -> Option<(String, bool)> {
        let mut class = node.parent();
        while let Some(n) = class {
            match n.kind() {
                "class_declaration" => break,
                "class_body" | "constructor_body" | "constructor_declaration" => {
                    class = n.parent();
                }
                _ => return None,
            }
        }
        let class = class?;
        let Some(superclass) = class.child_by_field_name("superclass") else {
            return Some(("Object".to_string(), true));
        };
        let mut ty = superclass.named_child(0)?;
        if ty.kind() == "generic_type" {
            ty = ty.named_child(0)?;
        }
        let unqualified = ty.kind() == "type_identifier";
        if ty.kind() == "scoped_type_identifier" {
            let mut cursor = ty.walk();
            ty = ty
                .named_children(&mut cursor)
                .filter(|c| c.kind() == "type_identifier")
                .last()?;
        }
        if ty.kind() != "type_identifier" {
            return None;
        }
        let name = text(ty, self.source);
        Some((name.to_string(), unqualified && self.jdk.is_jdk(name)))
    }

    /// The direct supertypes `node`'s header names (`extends`, `implements`,
    /// an interface's `extends`). A type that extends no class also has the
    /// JDK root, external: `Object` (`Enum` for an enum, `Record` for a
    /// record), whose overridable methods are [`OBJECT_METHODS`].
    fn direct_supertypes(&self, node: Node) -> Vec<Supertype> {
        let mut named: Vec<Supertype> = Vec::new();
        let clauses = [
            node.child_by_field_name("superclass"),
            node.child_by_field_name("interfaces"),
            find_child(node, "extends_interfaces"),
        ];
        for clause in clauses.into_iter().flatten() {
            for type_id in find_type_identifiers(clause) {
                named.push(Supertype {
                    name: text(type_id, self.source).to_string(),
                    external: false,
                });
            }
        }
        let root = match node.kind() {
            "enum_declaration" => Some("Enum"),
            "record_declaration" => Some("Record"),
            _ if node.child_by_field_name("superclass").is_none() => Some("Object"),
            _ => None,
        };
        named.extend(root.map(|name| Supertype {
            name: name.to_string(),
            external: true,
        }));
        named
    }

    /// D8: an `@Override` method overrides a same-named method of one of
    /// its type's direct supertypes; the JDK root only one it declares.
    fn push_overrides(&mut self, method: Node, id: SymbolId) {
        let Some(name_node) = method.child_by_field_name("name") else {
            return;
        };
        let supertypes = self.supertypes.last().cloned().unwrap_or_default();
        let first = self.relation_targets.len();
        mct_tree_sitter::push_overrides(
            &mut self.relations,
            &mut self.relation_targets,
            id,
            text(name_node, self.source),
            location(name_node),
            &supertypes,
            &OBJECT_METHODS,
        );
        // The supertype is named in the header, outside this type's scope.
        let inherits = self
            .supertypes
            .iter()
            .rev()
            .skip(1)
            .flatten()
            .any(|s| !s.external);
        for target in &mut self.relation_targets[first..] {
            target.target_module = target
                .qualifier
                .as_deref()
                .and_then(|q| self.jdk.package_of_last(q, inherits))
                .map(str::to_string);
        }
    }

    /// The package an import states, for the relation to the name it binds
    /// (pushed next). An import of a member (`a.Util.run`, `a.Outer.Inner`)
    /// also uses the type it goes through.
    fn pin_import(&mut self, owner: SymbolId, node: Node, path: Node, loc: Location) {
        let path = jdk::plain_path(text(path, self.source));
        let mut cursor = node.walk();
        let kinds: Vec<&str> = node.children(&mut cursor).map(|c| c.kind()).collect();
        let (through, name) = path.rsplit_once('.').unwrap_or(("", &path));
        // `import a.b.*;` names a package; `import a.b.Outer.*;` and
        // `import static a.b.Util.*;` a type.
        let (is_static, on_demand) = (kinds.contains(&"static"), kinds.contains(&"asterisk"));
        if on_demand && !is_static && !name.starts_with(char::is_uppercase) {
            return;
        }
        let ty = if is_static && !on_demand {
            through
        } else {
            path.as_str()
        };
        let package = jdk::stated_package(ty);
        if package.is_empty() {
            return;
        }
        // The top-level type the path goes through: `Outer` of `a.Outer.Inner`.
        let top = ty.split('.').nth(package.split('.').count());
        let jdk = path.starts_with("java.") || path.starts_with("javax.");
        if let Some(top) = top.filter(|top| *top != name && !jdk) {
            self.relation_targets.push(RelationTarget {
                relation: self.relations.len(),
                top_level: true,
                target_module: Some(package.clone()),
                ..Default::default()
            });
            self.push_relation(owner, RelationKind::References, top.to_string(), loc);
        }
        self.relation_targets.push(RelationTarget {
            relation: self.relations.len(),
            target_module: Some(package),
            ..Default::default()
        });
    }

    /// `import static a.Fmt.render;`: a member named after its type and
    /// package segment. A wildcard, a type import (uppercase last segment)
    /// and a path with no type before the member prove nothing.
    fn note_static_import(&mut self, path: &str) {
        let segments: Vec<&str> = path.split('.').map(str::trim).collect();
        let [.., package, ty, member] = segments.as_slice() else {
            return;
        };
        let upper = |s: &str| s.starts_with(|c: char| c.is_ascii_uppercase());
        if upper(member) || !upper(ty) || package.is_empty() || *member == "*" {
            return;
        }
        let jdk = matches!(segments.first(), Some(&"java" | &"javax"));
        let entry = (ty.to_string(), package.to_string(), jdk);
        // Two static imports binding one name prove neither.
        if self
            .static_imports
            .insert(member.to_string(), entry)
            .is_some()
        {
            self.static_imports
                .insert(member.to_string(), Default::default());
        }
    }

    fn finish(mut self) -> ParsedFile {
        // A bare call of a statically imported name reaches that member,
        // unless the file declares a method of the name: a declared method
        // hides the import.
        for (index, name) in std::mem::take(&mut self.static_calls) {
            let declared = self
                .symbols
                .iter()
                .any(|s| s.name == name && s.kind == SymbolKind::Method);
            let Some((ty, package, jdk)) = self.static_imports.get(&name) else {
                continue;
            };
            if declared || ty.is_empty() {
                continue;
            }
            let target = &mut self.relation_targets[index];
            if *jdk {
                target.external = true;
            } else {
                target.qualifier = Some(ty.clone());
                target.module = Some(package.clone());
            }
        }
        ParsedFile {
            symbols: self.symbols,
            relations: self.relations,
            relation_targets: self.relation_targets,
            symbol_details: self.details,
            entry_points: self.entry_points,
            join_points: self.join_points,
            ..Default::default()
        }
    }

    /// `import a.b.Type;` / `import static a.b.Type.member;` depend on the
    /// file declaring `Type` (a public Java type lives in `Type.java`): an
    /// `Imports` relation to that file's `Module` symbol, scoped to a path
    /// under the package segment `b`. A JDK package is external. A package
    /// wildcard names a directory, not a file, and records nothing.
    fn push_type_import(&mut self, owner: SymbolId, path: &str, loc: Location) {
        let segments: Vec<&str> = path.split('.').map(str::trim).collect();
        let Some(at) = segments
            .iter()
            .position(|s| s.starts_with(|c: char| c.is_ascii_uppercase()))
        else {
            return;
        };
        let external = matches!(segments.first(), Some(&"java" | &"javax"));
        let relation = self.relations.len();
        self.push_relation(owner, RelationKind::Imports, segments[at].to_string(), loc);
        self.relation_targets.push(RelationTarget {
            relation,
            target_module: Some(jdk::stated_package(&jdk::plain_path(
                &segments[..=at].join("."),
            )))
            .filter(|p| !p.is_empty() && !external),
            module: at
                .checked_sub(1)
                .map(|i| segments[i].to_string())
                .filter(|m| !m.is_empty()),
            kind: Some(SymbolKind::Module),
            external,
            ..Default::default()
        });
    }
}

/// Whether a class around `node` may inherit a method: it names a
/// superclass or interfaces, or it is the body of an anonymous class
/// (`new Base() { … }`). An inherited method hides a static import of the
/// same name (JLS 6.4.1), and its declaration is not in this file.
fn inherits_members(node: Node) -> bool {
    let mut ancestor = node.parent();
    while let Some(parent) = ancestor {
        match parent.kind() {
            "class_declaration"
            | "interface_declaration"
            | "enum_declaration"
            | "record_declaration" => {
                let mut cursor = parent.walk();
                let inherits = parent.children(&mut cursor).any(|c| {
                    matches!(
                        c.kind(),
                        "superclass" | "super_interfaces" | "extends_interfaces"
                    )
                });
                if inherits {
                    return true;
                }
            }
            "object_creation_expression"
                if parent
                    .children(&mut parent.walk())
                    .any(|c| c.kind() == "class_body") =>
            {
                return true;
            }
            _ => {}
        }
        ancestor = parent.parent();
    }
    false
}

/// What is written before `name` up to its dot (`a.b.Out` in `a.b.Out.Rec`),
/// empty for a name alone. `None` when that is no plain chain of names
/// (`Map.@N Entry`, `Out<T>.In`).
fn written_qualifier<'s>(name: Node, source: &'s str) -> Option<&'s str> {
    let parent = name.parent()?;
    let is_chained = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
    let chain = match parent.kind() {
        "scoped_type_identifier" | "scoped_identifier" | "field_access"
            if parent.start_byte() < name.start_byte() =>
        {
            source.get(parent.start_byte()..name.start_byte())?
        }
        // The tree lacks a qualifier `compat` blanked.
        "record_pattern" => {
            let before = source.get(..name.start_byte())?.trim_end();
            if !before.ends_with('.') {
                return Some("");
            }
            before
                .rsplit(|c: char| !is_chained(c))
                .next()
                .unwrap_or_default()
        }
        _ => return Some(""),
    };
    let chain = chain.trim_end().strip_suffix('.')?.trim_end();
    chain.chars().all(is_chained).then_some(chain)
}

/// `extends`/`implements` clauses wrap their `type_identifier`(s) in
/// grammar nodes (`superclass`, `super_interfaces` → `type_list`) with no
/// per-entry field name, so entries are found by kind rather than field.
/// One name per supertype: the last segment of `java.io.Serializable`, and
/// never the type arguments of `Comparable<Money>`.
fn find_type_identifiers(node: Node) -> Vec<Node> {
    let mut out = Vec::new();
    collect_type_identifiers(node, &mut out);
    out
}

fn collect_type_identifiers<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    match node.kind() {
        "type_identifier" => out.push(node),
        "type_arguments" | "annotation" | "marker_annotation" => {}
        "scoped_type_identifier" => {
            let mut cursor = node.walk();
            if let Some(last) = node
                .named_children(&mut cursor)
                .filter(|c| c.kind() == "type_identifier")
                .last()
            {
                out.push(last);
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect_type_identifiers(child, out);
            }
        }
    }
}

/// Last `identifier` in a possibly-dotted import path
/// (`scoped_identifier` chains), i.e. the imported class/member name.
/// Whether `declaration`'s modifiers hold both `static` and `final`.
fn is_static_final(declaration: Node) -> bool {
    let Some(modifiers) = find_child(declaration, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    let kinds: Vec<&str> = modifiers.children(&mut cursor).map(|c| c.kind()).collect();
    kinds.contains(&"static") && kinds.contains(&"final")
}

fn last_identifier(node: Node) -> Option<Node> {
    match node.kind() {
        "identifier" => Some(node),
        "scoped_identifier" => node.child_by_field_name("name").and_then(last_identifier),
        "asterisk" => None,
        _ => {
            let mut cursor = node.walk();
            let children: Vec<Node> = node.children(&mut cursor).collect();
            children.into_iter().rev().find_map(last_identifier)
        }
    }
}

/// The methods of `java.lang.Object` a subclass can override; every other
/// `Object` method is `final`.
const OBJECT_METHODS: [&str; 5] = ["equals", "hashCode", "toString", "clone", "finalize"];

/// Whether `method`'s modifiers carry `@Override` (or `@java.lang.Override`).
fn has_override_annotation(method: Node, source: &str) -> bool {
    let Some(modifiers) = find_child(method, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    let found = modifiers.children(&mut cursor).any(|m| {
        matches!(m.kind(), "marker_annotation" | "annotation")
            && m.child_by_field_name("name").is_some_and(|n| {
                let name = text(n, source);
                name == "Override" || name == "java.lang.Override"
            })
    });
    found
}

/// Positions where a `type_identifier` is not a plain use of the type: the
/// type of a `new` (a call), a supertype clause (an `extends`/`implements`),
/// the declaration of a type parameter, or a package-like qualifier of a
/// scoped name (only its last segment names the type).
fn is_declaration_or_covered_position(node: Node) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        "type_parameter" => true,
        "scoped_type_identifier" => {
            let mut cursor = parent.walk();
            let last = parent
                .named_children(&mut cursor)
                .filter(|c| c.kind() == "type_identifier")
                .last();
            last.is_none_or(|l| l.id() != node.id()) || is_covered_in_supertype_or_new(parent)
        }
        _ => is_covered_in_supertype_or_new(node),
    }
}

fn is_covered_in_supertype_or_new(node: Node) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        match ancestor.kind() {
            // `extends Base<Row>`, `new Box<Row>()`: `Row` is a plain use.
            "type_arguments" => return false,
            "superclass" | "super_interfaces" | "extends_interfaces" | "permits" => return true,
            "object_creation_expression" => {
                return ancestor.child_by_field_name("type").is_some_and(|t| {
                    t.start_byte() <= node.start_byte() && node.end_byte() <= t.end_byte()
                })
            }
            "class_body" | "interface_body" | "enum_body" | "block" | "method_declaration" => {
                return false
            }
            _ => current = ancestor.parent(),
        }
    }
    false
}

/// Whether `name` is a type parameter (`<T>`) of a declaration enclosing
/// `node`.
fn is_type_parameter(node: Node, name: &str, source: &str) -> bool {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if let Some(parameters) = ancestor.child_by_field_name("type_parameters") {
            let mut cursor = parameters.walk();
            let declares = parameters.named_children(&mut cursor).any(|p| {
                p.kind() == "type_parameter"
                    && p.named_child(0).is_some_and(|n| text(n, source) == name)
            });
            if declares {
                return true;
            }
        }
        current = ancestor.parent();
    }
    false
}
