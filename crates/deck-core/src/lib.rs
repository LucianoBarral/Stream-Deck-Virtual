//! Núcleo do deck: modelo, persistência e execução. Não depende do Windows.

pub mod engine;
pub mod model;
pub mod store;

pub use engine::{Engine, Event, Executor, Nav, Sink};
pub use model::*;
pub use store::{Loaded, Store};
