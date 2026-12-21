//! Windows native service adapters.
//!
//! These modules keep fakeable state and fail-closed behavior separate from
//! the Developer 1 application shell. Native implementations that require
//! platform APIs are explicit and never claim capability without a successful
//! service/device check.

pub mod audio;
pub mod consent;
pub mod credentials;
pub mod interrupt;
pub mod privacy;
pub mod voice;
