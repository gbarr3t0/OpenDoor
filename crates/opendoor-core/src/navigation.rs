//! Validação de endereços para navegação principal.
//!
//! Regras: apenas URLs absolutas `http` e `https`, com host, sem credenciais
//! embutidas, sem caracteres de controle e com tamanho limitado. Texto sem
//! esquema é rejeitado; nada é transformado em pesquisa em serviço externo.

use std::fmt;

use url::{ParseError, Url};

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
            Self::InvalidUrl => f.write_str("O endereço é inválido."),
        }
    }
}

impl std::error::Error for NavigationError {}

/// Valida uma entrada digitada e devolve a URL normalizada.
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
