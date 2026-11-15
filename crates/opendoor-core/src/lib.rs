//! Núcleo compartilhado do OpenDoor.
//!
//! Este crate **não é um motor web**. Ele contém apenas lógica independente de
//! plataforma e de interface, sem dependências de GTK, Android ou WebKitGTK.

pub mod navigation;
pub mod search;

pub use navigation::{
    resolve_address_bar_input, validate_navigation_url, NavigationError, MAX_URL_LEN,
};
pub use search::build_duckduckgo_search_url;
