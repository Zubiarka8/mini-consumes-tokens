//! Framework-specific extraction on top of the shared JS/TS walk, and
//! library-pattern regression tests for the shared parser.

pub(crate) mod angular;
pub(crate) mod jquery;
pub(crate) mod namespaces;
#[cfg(test)]
mod react;
pub(crate) mod vue;
