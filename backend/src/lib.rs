//! MunimJi backend library. Layers (dependencies point downwards only):
//! http → services → repositories → db; nlp is used by services; domain/utils by everyone.
pub mod clients;
pub mod config;
pub mod db;
pub mod domain;
pub mod error;
pub mod http;
pub mod nlp;
pub mod repositories;
pub mod services;
pub mod utils;
pub mod validation;
