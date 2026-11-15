//! Search URL construction. Opening the returned URL sends the query to that provider.

use url::Url;

use crate::navigation::{NavigationError, MAX_URL_LEN};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchProvider {
    #[default]
    DuckDuckGo,
    Bing,
}

impl SearchProvider {
    pub const ALL: [Self; 2] = [Self::DuckDuckGo, Self::Bing];

    pub const fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
        }
    }

    pub fn build_query_url(self, query: &str) -> Result<Url, NavigationError> {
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

        let mut url = Url::parse(match self {
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
        })
        .expect("search provider base URLs are valid constants");
        url.query_pairs_mut().append_pair("q", query);
        Ok(url)
    }
}

/// Builds a public DuckDuckGo page URL. This is not a search API request.
pub fn build_duckduckgo_search_url(query: &str) -> Result<Url, NavigationError> {
    SearchProvider::DuckDuckGo.build_query_url(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_provider_urls_and_encodes_queries() {
        for provider in SearchProvider::ALL {
            let url = provider.build_query_url("gatos e cães").unwrap();
            assert_eq!(url.scheme(), "https");
            assert_eq!(
                url.query_pairs().find(|(key, _)| key == "q").unwrap().1,
                "gatos e cães"
            );
        }
        assert_eq!(
            SearchProvider::DuckDuckGo
                .build_query_url("x")
                .unwrap()
                .host_str(),
            Some("duckduckgo.com")
        );
        assert_eq!(
            SearchProvider::Bing
                .build_query_url("x")
                .unwrap()
                .host_str(),
            Some("www.bing.com")
        );
    }

    #[test]
    fn rejects_invalid_queries() {
        assert_eq!(
            SearchProvider::DuckDuckGo.build_query_url(" \n "),
            Err(NavigationError::Empty)
        );
        assert_eq!(
            SearchProvider::Bing.build_query_url("a\nb"),
            Err(NavigationError::ControlCharacters)
        );
        assert_eq!(
            SearchProvider::Bing.build_query_url(&"a".repeat(MAX_URL_LEN + 1)),
            Err(NavigationError::TooLong)
        );
    }
}
