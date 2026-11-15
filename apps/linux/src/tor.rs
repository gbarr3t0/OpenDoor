use std::{net::SocketAddr, net::TcpStream, time::Duration};

use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession};

#[derive(Clone, Debug)]
pub struct TorSession {
    pub enabled: bool,
    pub proxy_uri: String,
    pub default_port: u16,
}

impl Default for TorSession {
    fn default() -> Self {
        Self {
            enabled: false,
            proxy_uri: "socks5://127.0.0.1:9050".to_string(),
            default_port: 9050,
        }
    }
}

impl TorSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_available(&self) -> bool {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.default_port));
        TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
    }

    pub fn configure_for_session(&self, session: &NetworkSession) {
        if !self.enabled || !self.is_available() {
            return;
        }
        let settings = NetworkProxySettings::new(
            Some(self.proxy_uri.as_str()),
            Some(&["localhost", "127.0.0.1"]),
        );
        session.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&settings));
    }
}
