//! Leitura do Client.txt do PoE2.
pub mod parser;

pub use parser::{LogEvent, parse_line};
