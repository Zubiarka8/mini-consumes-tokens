//! Functions a member names: `Shape.prototype.area = function () {}`,
//! `this.area = () => {}`, `api.start = function () {}` and
//! `{ start: function () {} }`.
//!
//! Each is a `Method`: a member call can reach it, a bare call (`fetch()`)
//! never does. The parent is the object as the source names it.
//!
//! Inside a function, only a prototype's and `this`'s are symbols. Any other
//! (`el.onclick = () => save()`, `useQuery({ queryFn: () => load() })`) is a
//! callback of that function, which keeps its calls: a symbol nothing calls
//! would cut the function off from them.

use super::{details, member_name, rightmost_name, text, Walker};
use mct_core::{SymbolId, SymbolKind};
use mct_tree_sitter::location;
use tree_sitter::Node;

impl Walker<'_> {
    /// Records `left = function () {}` when `left` names a member, and
    /// returns whether it did.
    pub(super) fn visit_assigned_function(
        &mut self,
        assignment: Node,
        left: Node,
        function: Node,
        owner: SymbolId,
        depth: u32,
    ) -> bool {
        if left.kind() != "member_expression" {
            return false;
        }
        let (Some(object), Some(property)) = (
            left.child_by_field_name("object"),
            left.child_by_field_name("property"),
        ) else {
            return false;
        };
        let name = text(property, self.source);
        let parent = if object.kind() == "this" {
            let class = self.this_class.and_then(|i| self.classes.get(i));
            // The class body's own declaration is the symbol already.
            if class.is_some_and(|c| c.fields.contains_key(name) || c.methods.contains(name)) {
                return false;
            }
            class
                .map(|c| c.name.clone())
                .or_else(|| self.constructor_function(owner))
        } else if let Some(prototype_of) = prototype_owner(object, self.source) {
            Some(prototype_of)
        } else if self.enclosing_function(owner).is_none() {
            rightmost_name(object).map(|n| text(n, self.source).to_string())
        } else {
            return false;
        };
        // Located at the function, as a CommonJS export is.
        self.push_member_function(
            name.to_string(),
            parent,
            function,
            assignment,
            function,
            depth,
        );
        true
    }

    /// Records the `pair` `name: function () {}` of an object literal
    /// outside any function, and returns whether it did.
    pub(super) fn visit_function_property(
        &mut self,
        pair: Node,
        owner: SymbolId,
        depth: u32,
    ) -> bool {
        let (Some(key), Some(value)) = (
            pair.child_by_field_name("key"),
            pair.child_by_field_name("value"),
        ) else {
            return false;
        };
        if !matches!(value.kind(), "arrow_function" | "function_expression")
            || self.enclosing_function(owner).is_some()
        {
            return false;
        }
        let Some(name) = member_name(key, self.source) else {
            return false;
        };
        let name = name.to_string();
        let holder = pair.parent().and_then(|object| object.parent());
        let parent = holder.and_then(|holder| match holder.kind() {
            "variable_declarator" => holder
                .child_by_field_name("name")
                .filter(|n| n.kind() == "identifier")
                .map(|n| text(n, self.source).to_string()),
            "assignment_expression" => holder
                .child_by_field_name("left")
                .and_then(|left| prototype_owner(left, self.source)),
            _ => None,
        });
        self.push_member_function(name, parent, pair, pair, value, depth);
        true
    }

    fn push_member_function(
        &mut self,
        name: String,
        parent: Option<String>,
        at: Node,
        declaration: Node,
        function: Node,
        depth: u32,
    ) {
        let id = self.push_symbol(name, SymbolKind::Method, location(at), parent);
        self.details.push(details::function_detail(
            declaration,
            function,
            id,
            self.source,
        ));
        self.push_parameters(function, id);
        self.visit_function_like_body(function, id, depth);
    }

    /// The name of `owner` when it is a function written as a constructor is
    /// (`function Shape() { this.area = … }`).
    fn constructor_function(&self, owner: SymbolId) -> Option<String> {
        self.enclosing_function(owner)
            .filter(|name| name.starts_with(char::is_uppercase))
    }
}

/// `Shape` for `Shape.prototype` and `ns.Shape.prototype`.
fn prototype_owner(object: Node, source: &str) -> Option<String> {
    if object.kind() != "member_expression"
        || text(object.child_by_field_name("property")?, source) != "prototype"
    {
        return None;
    }
    rightmost_name(object.child_by_field_name("object")?).map(|n| text(n, source).to_string())
}
