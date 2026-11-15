//! Construção de URLs de pesquisa.
//!
//! A pesquisa usa a página pública do DuckDuckGo, não uma API. Ao abrir o
//! resultado, a consulta é enviada ao provedor pelo navegador e o usuário pode
//! escolher usar ou não o mecanismo de busca.

use url::Url;

use crate::navigation::{NavigationError, MAX_URL_LEN};

/// Monta a URL pública de pesquisa do DuckDuckGo.
///
/// A função não faz I/O; a própria WebView abre a URL em texto, sem login nem
/// chave de API.
pub fn build_duckduckgo_search_url(query: &str) -> Result<Url, NavigationError> {
    let query = query.trim();

    if query.is_empty() {
        return Err(NavigationError::Empty);
    }
    if query.len() > MAX_URL_LEN {
        return Err(NavigationError::TooLong);
    }
    if query.chars().any(char::is_control) {
        return Err(NavigationError::ControlCharacters);
    }

    let mut url = Url::parse("https://duckduckgo.com/")
        .expect("a URL-base de pesquisa é uma constante válida");
    url.query_pairs_mut().append_pair("q", query);

    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_search_url_and_encodes_query() {
        let url = build_duckduckgo_search_url("gatos e cães").unwrap();

        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("duckduckgo.com"));
        assert_eq!(
            url.query_pairs().find(|(key, _)| key == "q").unwrap().1,
            "gatos e cães"
        );
    }

    #[test]
    fn rejects_empty_query() {
        assert_eq!(build_duckduckgo_search_url("   "), Err(NavigationError::Empty));
    }

    #[test]
    fn rejects_control_characters() {
        assert_eq!(
            build_duckduckgo_search_url("gatos\ncães"),
            Err(NavigationError::ControlCharacters)
        );
    }

    #[test]
    fn rejects_overlong_query() {
        let query = "a".repeat(MAX_URL_LEN + 1);
        assert_eq!(build_duckduckgo_search_url(&query), Err(NavigationError::TooLong));
    }
}
