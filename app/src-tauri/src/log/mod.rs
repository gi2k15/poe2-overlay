//! Leitura do Client.txt do PoE2.
pub mod discover;
pub mod parser;
pub mod tail;

pub use parser::{LogEvent, parse_line};
