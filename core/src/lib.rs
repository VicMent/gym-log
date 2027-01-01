//! Everything the gym app knows and decides, without a screen.
pub mod claude;
pub mod energy;
pub mod exercises;
pub mod food;
pub mod model;
pub mod note;
pub mod planner;
pub mod progress;
pub mod server;
pub mod store;
pub mod sync;

pub use model::*;
