//! Decide o que fazer com o texto digitado na barra de endereço.
//!
//! A busca é opcional: por padrão o chamador passa `None` e nada é enviado a
//! provedor nenhum. Com um provedor escolhido, só texto comum vira busca; esquemas
//! perigosos, credenciais embutidas, entrada vazia e caracteres de controle
//! continuam sendo erro.

use url::Url;

use crate::navigation::{resolve_address_bar_input, NavigationError};
use crate::search::SearchProvider;

/// O que a barra de endereço deve fazer com a entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddressAction {
    /// Navegar para esta URL.
    Navigate(Url),
    /// Abrir a página de busca do provedor. Abrir `url` envia o texto
    /// digitado a esse provedor.
    Search { provider: SearchProvider, url: Url },
}

/// Interpreta a entrada da barra de endereço.
///
/// `search` é o provedor escolhido pela pessoa, ou `None` se a busca estiver
/// desligada (o padrão).
pub fn decide_address_bar_action(
    input: &str,
    search: Option<SearchProvider>,
) -> Result<AddressAction, NavigationError> {
    let error = match resolve_address_bar_input(input) {
        Ok(url) => return Ok(AddressAction::Navigate(url)),
        Err(error) => error,
    };

    let Some(provider) = search else {
        return Err(error);
    };

    let is_plain_text = match &error {
        NavigationError::NotAnAddress => true,
        // "site:example.com gatos" parece ter esquema, mas tem espaço: é texto.
        NavigationError::UnsupportedScheme(_) => input.trim().chars().any(char::is_whitespace),
        _ => false,
    };

    if !is_plain_text {
        return Err(error);
    }

    provider
        .build_query_url(input)
        .map(|url| AddressAction::Search { provider, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DDG: Option<SearchProvider> = Some(SearchProvider::DuckDuckGo);

    fn expect_search(input: &str, provider: SearchProvider) -> Url {
        match decide_address_bar_action(input, Some(provider)).unwrap() {
            AddressAction::Search { provider: got, url } => {
                assert_eq!(got, provider);
                url
            }
            other => panic!("esperava busca para {input:?}, veio {other:?}"),
        }
    }

    #[test]
    fn valid_addresses_navigate_whether_or_not_search_is_on() {
        for search in [None, DDG] {
            match decide_address_bar_action("exemplo.org", search).unwrap() {
                AddressAction::Navigate(url) => assert_eq!(url.as_str(), "https://exemplo.org/"),
                other => panic!("esperava navegação, veio {other:?}"),
            }
            assert!(matches!(
                decide_address_bar_action("http://example.com", search),
                Ok(AddressAction::Navigate(_))
            ));
        }
    }

    #[test]
    fn plain_text_is_rejected_when_search_is_off() {
        assert_eq!(
            decide_address_bar_action("gatos", None),
            Err(NavigationError::NotAnAddress)
        );
        assert_eq!(
            decide_address_bar_action("gatos fofos", None),
            Err(NavigationError::NotAnAddress)
        );
    }

    #[test]
    fn plain_text_becomes_search_when_enabled() {
        let url = expect_search("gatos fofos", SearchProvider::DuckDuckGo);
        assert_eq!(url.host_str(), Some("duckduckgo.com"));
        assert_eq!(
            url.query_pairs().find(|(key, _)| key == "q").unwrap().1,
            "gatos fofos"
        );

        let url = expect_search("gatos", SearchProvider::DuckDuckGo);
        assert_eq!(
            url.query_pairs().find(|(key, _)| key == "q").unwrap().1,
            "gatos"
        );
    }

    #[test]
    fn selected_provider_is_the_one_used() {
        let url = expect_search("gatos", SearchProvider::Bing);
        assert_eq!(url.host_str(), Some("www.bing.com"));
    }

    #[test]
    fn dangerous_schemes_never_become_searches() {
        for input in [
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            "about:blank",
            "mailto:a@example.com",
        ] {
            assert!(
                matches!(
                    decide_address_bar_action(input, DDG),
                    Err(NavigationError::UnsupportedScheme(_))
                ),
                "deveria rejeitar: {input}"
            );
        }
    }

    #[test]
    fn embedded_credentials_never_become_searches() {
        assert_eq!(
            decide_address_bar_action("user@example.com", DDG),
            Err(NavigationError::EmbeddedCredentials)
        );
    }

    #[test]
    fn search_operator_with_a_space_becomes_a_search() {
        let url = expect_search("site:example.com gatos", SearchProvider::DuckDuckGo);
        assert_eq!(
            url.query_pairs().find(|(key, _)| key == "q").unwrap().1,
            "site:example.com gatos"
        );
        assert!(matches!(
            decide_address_bar_action("site:example.com gatos", None),
            Err(NavigationError::UnsupportedScheme(_))
        ));
    }

    #[test]
    fn scheme_like_text_without_a_space_is_still_rejected() {
        assert!(matches!(
            decide_address_bar_action("site:example.com", DDG),
            Err(NavigationError::UnsupportedScheme(_))
        ));
    }

    #[test]
    fn empty_and_control_input_never_become_searches() {
        assert_eq!(
            decide_address_bar_action("", DDG),
            Err(NavigationError::Empty)
        );
        assert_eq!(
            decide_address_bar_action("   ", DDG),
            Err(NavigationError::Empty)
        );
        assert_eq!(
            decide_address_bar_action("gatos\nfofos", DDG),
            Err(NavigationError::ControlCharacters)
        );
    }
}
