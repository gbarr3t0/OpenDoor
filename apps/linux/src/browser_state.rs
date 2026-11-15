use std::collections::VecDeque;

use opendoor_core::{build_duckduckgo_search_url, NavigationError};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchProvider {
    #[default]
    DuckDuckGo,
}

impl SearchProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo (página pública; não é API)",
        }
    }

    pub fn build_query_url(self, query: &str) -> Result<String, NavigationError> {
        match self {
            Self::DuckDuckGo => build_duckduckgo_search_url(query).map(|url| url.to_string()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BrowserSettings {
    pub search_provider: SearchProvider,
    pub javascript_enabled: bool,
    pub private_mode: bool,
    pub tor_mode: bool,
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            search_provider: SearchProvider::DuckDuckGo,
            javascript_enabled: true,
            private_mode: false,
            tor_mode: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserBookmark {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserTab {
    pub id: usize,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug)]
pub struct BrowserSession {
    pub tabs: Vec<BrowserTab>,
    pub active_tab: usize,
    pub history: VecDeque<String>,
    pub bookmarks: Vec<BrowserBookmark>,
    pub settings: BrowserSettings,
    next_tab_id: usize,
}

impl Default for BrowserSession {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: 0,
            history: VecDeque::new(),
            bookmarks: Vec::new(),
            settings: BrowserSettings::default(),
            next_tab_id: 1,
        }
    }
}

impl BrowserSession {
    pub const MAX_TABS: usize = 8;
    pub const MAX_HISTORY: usize = 100;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_tab(&mut self, url: &str) -> Option<usize> {
        if self.tabs.len() >= Self::MAX_TABS {
            return None;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(BrowserTab {
            id,
            title: "Nova aba".to_string(),
            url: url.to_string(),
        });
        self.active_tab = self.tabs.len() - 1;
        Some(id)
    }

    pub fn activate_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active_tab = index;
        }
    }

    pub fn activate_tab_by_id(&mut self, id: usize) -> Option<usize> {
        let index = self.tabs.iter().position(|tab| tab.id == id)?;
        self.active_tab = index;
        Some(index)
    }

    pub fn close_tab(&mut self, index: usize) -> Option<usize> {
        if index >= self.tabs.len() {
            return None;
        }
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active_tab = 0;
            return None;
        }
        if self.active_tab > index {
            self.active_tab -= 1;
        } else if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        Some(self.active_tab)
    }

    pub fn current_url(&self) -> Option<&str> {
        self.tabs.get(self.active_tab).map(|tab| tab.url.as_str())
    }

    pub fn set_tab_title(&mut self, index: usize, title: &str) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.title = title.to_string();
        }
    }

    pub fn set_tab_url(&mut self, index: usize, url: &str) {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.url = url.to_string();
        }
    }

    pub fn add_history(&mut self, url: &str) {
        if url.is_empty() || self.history.front().is_some_and(|item| item == url) {
            return;
        }
        self.history.push_front(url.to_string());
        self.history.truncate(Self::MAX_HISTORY);
    }

    pub fn add_bookmark(&mut self, title: &str, url: &str) -> bool {
        if url.is_empty() || self.bookmarks.iter().any(|bookmark| bookmark.url == url) {
            return false;
        }
        self.bookmarks.push(BrowserBookmark {
            title: title.to_string(),
            url: url.to_string(),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_are_limited_and_switchable() {
        let mut session = BrowserSession::new();
        let first = session.add_tab("https://one.example").unwrap();
        let second = session.add_tab("https://two.example").unwrap();
        assert_eq!(session.activate_tab_by_id(first), Some(0));
        assert_eq!(session.current_url(), Some("https://one.example"));
        assert!(session.activate_tab_by_id(second).is_some());
        for _ in 2..BrowserSession::MAX_TABS {
            assert!(session.add_tab("about:blank").is_some());
        }
        assert!(session.add_tab("about:blank").is_none());
    }

    #[test]
    fn closing_tabs_keeps_active_index_valid() {
        let mut session = BrowserSession::new();
        session.add_tab("https://one.example");
        session.add_tab("https://two.example");
        session.add_tab("https://three.example");
        assert_eq!(session.close_tab(2), Some(1));
        assert_eq!(session.tabs.len(), 2);
        assert_eq!(session.close_tab(0), Some(0));
        assert_eq!(session.current_url(), Some("https://two.example"));
    }

    #[test]
    fn history_is_bounded_and_deduplicates_current_page() {
        let mut session = BrowserSession::new();
        session.add_history("https://a.example");
        session.add_history("https://a.example");
        for i in 0..BrowserSession::MAX_HISTORY + 10 {
            session.add_history(&format!("https://{i}.example"));
        }
        assert_eq!(session.history.len(), BrowserSession::MAX_HISTORY);
        assert_eq!(session.history.front().unwrap(), "https://109.example");
    }

    #[test]
    fn bookmarks_deduplicate_by_url() {
        let mut session = BrowserSession::new();
        assert!(session.add_bookmark("Example", "https://example.com"));
        assert!(!session.add_bookmark("Example again", "https://example.com"));
        assert_eq!(session.bookmarks.len(), 1);
    }
}
