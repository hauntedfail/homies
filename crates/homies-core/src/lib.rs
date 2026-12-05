//! UI-agnostic domain engine for Homies (Telegram chats, Secret Chats, and Dual-Plane Agent View).

pub use homies_hermes;
pub use homies_security;
pub use homies_tdlib;

/// Target TDLib version enforced by the core engine.
pub const CORE_TDLIB_VERSION: &str = homies_tdlib::TDLIB_TARGET_VERSION;
