//! Validação de endereços para navegação principal.
//!
//! Regras: apenas URLs absolutas `http` e `https`, com host, sem credenciais
//! embutidas, sem caracteres de controle e com tamanho limitado.
//!
//! [`validate_navigation_url`] é estrita e não adivinha nada. Já
//! [`resolve_address_bar_input`] é o que a barra de endereço usa: aceita um
//! endereço sem esquema e assume `https://`, mas nunca transforma texto em
//! pesquisa em serviço externo.

use std::fmt;

use url::{Host, ParseError, Url};

/// Tamanho máximo aceito para o endereço, em bytes. Valor provisório.
pub const MAX_URL_LEN: usize = 2048;

/// Motivo pelo qual um endereço foi rejeitado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationError {
    /// Entrada vazia ou só com espaços.
    Empty,
    /// Entrada maior que [`MAX_URL_LEN`].
    TooLong,
    /// Entrada com caracteres de controle (quebras de linha, tabulação etc.).
    ControlCharacters,
    /// Endereço sem esquema (por exemplo, `example.com`).
    MissingScheme,
    /// Endereço sem host.
    MissingHost,
    /// Esquema diferente de `http` e `https`.
    UnsupportedScheme(String),
    /// Usuário ou senha embutidos na URL.
    EmbeddedCredentials,
    /// Texto sem esquema que não parece um endereço (por exemplo, uma palavra
    /// solta ou uma frase). Pesquisa na web não está implementada.
    NotAnAddress,
    /// URL malformada por outro motivo.
    InvalidUrl,
}

impl fmt::Display for NavigationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("Digite um endereço."),
            Self::TooLong => f.write_str("O endereço é longo demais."),
            Self::ControlCharacters => f.write_str("O endereço contém caracteres de controle."),
            Self::MissingScheme => {
                f.write_str("Informe o endereço completo, começando com http:// ou https://.")
            }
            Self::MissingHost => f.write_str("O endereço não tem um host."),
            Self::UnsupportedScheme(scheme) => {
                write!(
                    f,
                    "Esquema não suportado: \"{scheme}\". Use http:// ou https://."
                )
            }
            Self::EmbeddedCredentials => {
                f.write_str("Endereços com usuário ou senha embutidos não são aceitos.")
            }
            Self::NotAnAddress => f.write_str(
                "Isso não parece um endereço. A pesquisa na web não está implementada; \
                 digite algo como exemplo.org.",
            ),
            Self::InvalidUrl => f.write_str("O endereço é inválido."),
        }
    }
}

impl std::error::Error for NavigationError {}

/// Valida uma URL completa e devolve a URL normalizada.
///
/// Só aceita URLs absolutas `http`/`https`. Não faz pesquisa nem adivinha
/// esquema.
pub fn validate_navigation_url(input: &str) -> Result<Url, NavigationError> {
    let input = input.trim();

    if input.is_empty() {
        return Err(NavigationError::Empty);
    }
    if input.len() > MAX_URL_LEN {
        return Err(NavigationError::TooLong);
    }
    if input.chars().any(char::is_control) {
        return Err(NavigationError::ControlCharacters);
    }

    let url = Url::parse(input).map_err(|error| match error {
        ParseError::RelativeUrlWithoutBase => NavigationError::MissingScheme,
        ParseError::EmptyHost => NavigationError::MissingHost,
        _ => NavigationError::InvalidUrl,
    })?;

    match url.scheme() {
        "http" | "https" => {}
        other => return Err(NavigationError::UnsupportedScheme(other.to_owned())),
    }

    if url.host_str().is_none() {
        return Err(NavigationError::MissingHost);
    }

    if !url.username().is_empty() || url.password().is_some() {
        return Err(NavigationError::EmbeddedCredentials);
    }

    Ok(url)
}

/// Interpreta o texto digitado na barra de endereço.
///
/// * Com esquema explícito (`http://...`, `javascript:...`, `data:...`), usa
///   [`validate_navigation_url`] sem alterar nada.
/// * Sem esquema, assume `https://` (nunca `http://`) e só aceita se o host
///   parecer um endereço: IP, `localhost` ou um domínio com ponto.
///
/// Texto que não parece um endereço é rejeitado com
/// [`NavigationError::NotAnAddress`]; nada é enviado a um serviço de pesquisa.
pub fn resolve_address_bar_input(input: &str) -> Result<Url, NavigationError> {
    let input = input.trim();

    if input.is_empty() {
        return Err(NavigationError::Empty);
    }
    if input.len() > MAX_URL_LEN {
        return Err(NavigationError::TooLong);
    }
    if input.chars().any(char::is_control) {
        return Err(NavigationError::ControlCharacters);
    }

    if has_explicit_scheme(input) {
        return validate_navigation_url(input);
    }

    if input.chars().any(char::is_whitespace) {
        return Err(NavigationError::NotAnAddress);
    }

    let url = validate_navigation_url(&format!("https://{input}"))?;

    let looks_like_address = match url.host() {
        Some(Host::Ipv4(_)) | Some(Host::Ipv6(_)) => true,
        Some(Host::Domain(domain)) => {
            domain == "localhost" || domain.trim_end_matches('.').contains('.')
        }
        None => false,
    };

    if looks_like_address {
        Ok(url)
    } else {
        Err(NavigationError::NotAnAddress)
    }
}

/// Indica se a entrada começa com um esquema (`algo:`), distinguindo-o de um
/// host com porta (`exemplo.org:8080`).
fn has_explicit_scheme(input: &str) -> bool {
    if input.contains("://") {
        return true;
    }

    let Some((head, tail)) = input.split_once(':') else {
        return false;
    };

    let mut chars = head.chars();
    let valid_scheme = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !valid_scheme {
        return false;
    }

    // "host:8080" é host com porta, não esquema.
    let after_colon = tail.split(['/', '?', '#']).next().unwrap_or("");
    let looks_like_port =
        !after_colon.is_empty() && after_colon.chars().all(|c| c.is_ascii_digit());
    !looks_like_port
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- validate_navigation_url (estrita) ----

    #[test]
    fn accepts_http_and_https() {
        assert!(validate_navigation_url("http://example.com").is_ok());
        assert!(validate_navigation_url("https://example.com/path?q=1#frag").is_ok());
    }

    #[test]
    fn trims_surrounding_whitespace() {
        let url = validate_navigation_url("  https://example.com/  ").unwrap();
        assert_eq!(url.as_str(), "https://example.com/");
    }

    #[test]
    fn normalizes_scheme_and_host_case() {
        let url = validate_navigation_url("HTTPS://EXAMPLE.com/Path").unwrap();
        assert_eq!(url.as_str(), "https://example.com/Path");
    }

    #[test]
    fn accepts_port_and_ipv6_literal() {
        assert!(validate_navigation_url("https://example.com:8443/").is_ok());
        let url = validate_navigation_url("http://[::1]:8080/").unwrap();
        assert_eq!(url.host_str(), Some("[::1]"));
    }

    #[test]
    fn rejects_empty_input() {
        assert_eq!(validate_navigation_url(""), Err(NavigationError::Empty));
        assert_eq!(
            validate_navigation_url("   \t "),
            Err(NavigationError::Empty)
        );
    }

    #[test]
    fn rejects_overlong_input() {
        let input = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert_eq!(
            validate_navigation_url(&input),
            Err(NavigationError::TooLong)
        );
    }

    #[test]
    fn rejects_control_characters() {
        assert_eq!(
            validate_navigation_url("https://exam\nple.com"),
            Err(NavigationError::ControlCharacters)
        );
        assert_eq!(
            validate_navigation_url("https://example.com/\u{0007}"),
            Err(NavigationError::ControlCharacters)
        );
    }

    #[test]
    fn rejects_input_without_scheme() {
        assert_eq!(
            validate_navigation_url("example.com"),
            Err(NavigationError::MissingScheme)
        );
    }

    #[test]
    fn rejects_active_and_local_schemes() {
        for input in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<h1>oi</h1>",
            "about:blank",
            "ftp://example.com/",
        ] {
            assert!(
                matches!(
                    validate_navigation_url(input),
                    Err(NavigationError::UnsupportedScheme(_))
                ),
                "deveria rejeitar: {input}"
            );
        }
    }

    #[test]
    fn rejects_embedded_credentials() {
        for input in [
            "https://user@example.com/",
            "https://user:pass@example.com/",
            "https://example.com@evil.example/",
        ] {
            assert_eq!(
                validate_navigation_url(input),
                Err(NavigationError::EmbeddedCredentials),
                "deveria rejeitar: {input}"
            );
        }
    }

    #[test]
    fn rejects_missing_host() {
        assert_eq!(
            validate_navigation_url("https://"),
            Err(NavigationError::MissingHost)
        );
    }

    #[test]
    fn rejects_invalid_host_characters() {
        assert_eq!(
            validate_navigation_url("https://exa mple.com/"),
            Err(NavigationError::InvalidUrl)
        );
    }

    // ---- resolve_address_bar_input (barra de endereço) ----

    #[test]
    fn bar_adds_https_to_bare_domain() {
        let url = resolve_address_bar_input("example.com").unwrap();
        assert_eq!(url.as_str(), "https://example.com/");
    }

    #[test]
    fn bar_keeps_explicit_scheme() {
        let url = resolve_address_bar_input("http://example.com").unwrap();
        assert_eq!(url.as_str(), "http://example.com/");
        let url = resolve_address_bar_input("https://example.com/a").unwrap();
        assert_eq!(url.as_str(), "https://example.com/a");
    }

    #[test]
    fn bar_accepts_port_path_and_query_without_scheme() {
        let url = resolve_address_bar_input("example.com:8080/a?b=1#c").unwrap();
        assert_eq!(url.as_str(), "https://example.com:8080/a?b=1#c");
    }

    #[test]
    fn bar_normalizes_case_and_trims() {
        let url = resolve_address_bar_input("  EXAMPLE.com/Path  ").unwrap();
        assert_eq!(url.as_str(), "https://example.com/Path");
    }

    #[test]
    fn bar_accepts_localhost_and_ip_addresses() {
        assert_eq!(
            resolve_address_bar_input("localhost:3000")
                .unwrap()
                .as_str(),
            "https://localhost:3000/"
        );
        assert_eq!(
            resolve_address_bar_input("192.168.0.1").unwrap().as_str(),
            "https://192.168.0.1/"
        );
        assert_eq!(
            resolve_address_bar_input("[::1]:8080").unwrap().as_str(),
            "https://[::1]:8080/"
        );
    }

    #[test]
    fn bar_accepts_internationalized_domain() {
        assert!(resolve_address_bar_input("exämple.com").is_ok());
    }

    #[test]
    fn bar_rejects_words_and_phrases_instead_of_searching() {
        for input in ["gatos", "hello world", "o que é rust?", "foo."] {
            assert_eq!(
                resolve_address_bar_input(input),
                Err(NavigationError::NotAnAddress),
                "deveria rejeitar: {input}"
            );
        }
    }

    #[test]
    fn bar_rejects_active_schemes_even_without_slashes() {
        for input in [
            "javascript:alert(1)",
            "data:text/html,x",
            "mailto:a@example.com",
            "about:blank",
            "file:///etc/passwd",
            "ftp://example.com",
        ] {
            assert!(
                matches!(
                    resolve_address_bar_input(input),
                    Err(NavigationError::UnsupportedScheme(_))
                ),
                "deveria rejeitar: {input}"
            );
        }
    }

    #[test]
    fn bar_does_not_treat_scheme_like_port_as_javascript() {
        // "javascript:80" vira https://javascript:80, cujo host não tem ponto.
        assert_eq!(
            resolve_address_bar_input("javascript:80"),
            Err(NavigationError::NotAnAddress)
        );
    }

    #[test]
    fn bar_rejects_embedded_credentials_without_scheme() {
        assert_eq!(
            resolve_address_bar_input("user@example.com"),
            Err(NavigationError::EmbeddedCredentials)
        );
        assert!(resolve_address_bar_input("user:pass@example.com").is_err());
    }

    #[test]
    fn bar_rejects_empty_control_and_overlong_input() {
        assert_eq!(resolve_address_bar_input(""), Err(NavigationError::Empty));
        assert_eq!(
            resolve_address_bar_input("   "),
            Err(NavigationError::Empty)
        );
        assert_eq!(
            resolve_address_bar_input("exam\nple.com"),
            Err(NavigationError::ControlCharacters)
        );
        let long = format!("{}.com", "a".repeat(MAX_URL_LEN));
        assert_eq!(
            resolve_address_bar_input(&long),
            Err(NavigationError::TooLong)
        );
    }
}
