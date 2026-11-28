//! Library-specific extraction on top of the shared Python walk, and the
//! library-pattern regression tests. Only `cffi` holds production code;
//! every other module is a test module for a pattern the shared parser
//! already handles.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub(crate) mod cffi;
#[cfg(test)]
mod support;
#[cfg(test)]
pub(crate) use support::*;

#[cfg(test)]
mod boto3;
#[cfg(test)]
mod certifi;
#[cfg(test)]
mod charset_normalizer;
#[cfg(test)]
mod cryptography;
#[cfg(test)]
mod customtkinter;
#[cfg(test)]
mod dearpygui;
#[cfg(test)]
mod django;
#[cfg(test)]
mod flask;
#[cfg(test)]
mod idna;
#[cfg(test)]
mod kivy;
#[cfg(test)]
mod packaging;
#[cfg(test)]
mod pygame;
#[cfg(test)]
mod pyside6;
#[cfg(test)]
mod requests;
#[cfg(test)]
mod typing_extensions;
#[cfg(test)]
mod urllib3;
