pub mod admin;
mod chess;
pub mod chess_results;
#[cfg(not(target_arch = "wasm32"))]
pub mod db;
#[cfg(not(target_arch = "wasm32"))]
pub mod external_pairing;
pub mod import;
pub mod offline;
pub mod pairing;
pub mod pgn;
pub mod print_template;
pub mod prizes;
pub mod report;
pub mod schedule;
pub mod team;
pub mod tiebreak;
pub mod types;
