use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchProvider {
    DuckDuckGo,
}

impl SearchProvider {
    pub fn label(self) -> &'static str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
        }
    }

    pub fn build_query_url(self, query: &str) -> String {
        match self {
            Self::DuckDuckGo => {
                let q = urlencoding::encode(query);
                format!("https://duckduckgo.com/?q={q}")
            }
        }
    }
}

impl Default for SearchProvider {
    fn default() -> Self {
        Self::DuckDuckGo
    }
}

#[derive(Clone, Debug, Default)]
pub struct BrowserSettings {
    pub search_provider: SearchProvider,
    pub strict_security: bool,
    pub tor_mode: bool,
    pub private_mode: bool,
}

#[derive(Clone, Debug, Default)]
pub struct BrowserBookmark {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Default)]
pub struct BrowserTab {
    pub id: usize,
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Default)]
pub struct BrowserSession {
    pub tabs: Vec<BrowserTab>,
    pub active_tab: usize,
    pub history: VecDeque<String>,
    pub bookmarks: Vec<BrowserBookmark>,
    pub settings: BrowserSettings,
}

impl BrowserSession {
    pub fn new() -> Self {
        let mut session = Self::default();
        session.add_tab("https://duckduckgo.com/");
        session
    }

    pub fn add_tab(&mut self, url: &str) -> usize {
        let id = self.tabs.iter().map(|tab| tab.id).max().unwrap_or(0) + 1;
        self.tabs.push(BrowserTab {
            id,
            title: "Nova aba".to_string(),
            url: url.to_string(),
        });
        self.active_tab = self.tabs.len() - 1;
        id
    }

    pub fn activate_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active_tab = index;
        }
    }

    pub fn activate_tab_by_id(&mut self, id: usize) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.active_tab = index;
        }
    }

    pub fn current_url(&self) -> Option<String> {
        self.tabs.get(self.active_tab).map(|tab| tab.url.clone())
    }

    pub fn current_tab(&self) -> Option<&BrowserTab> {
        self.tabs.get(self.active_tab)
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
        if url.is_empty() {
            return;
        }
        if self.history.front().map(|item| item == url).unwrap_or(false) {
            return;
        }
        self.history.push_front(url.to_string());
        while self.history.len() > 20 {
            self.history.pop_back();
        }
    }

    pub fn add_bookmark(&mut self, title: &str, url: &str) {
        if url.is_empty() {
            return;
        }
        let entry = BrowserBookmark {
            title: title.to_string(),
            url: url.to_string(),
        };
        if !self.bookmarks.iter().any(|bookmark| bookmark.url == entry.url) {
            self.bookmarks.push(entry);
        }
    }
}
