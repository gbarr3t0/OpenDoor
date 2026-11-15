//! Shared logic independent of GTK, Android, and WebKit.

pub mod navigation;
pub mod search;

pub use navigation::{
    resolve_address_bar_input, validate_navigation_url, NavigationError, MAX_URL_LEN,
};
pub use search::{build_duckduckgo_search_url, SearchProvider};
