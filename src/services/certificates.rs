use std::sync::Arc;
use std::time::Duration;

use laravel::http::client::reqwest::Url;
use laravel::time::Timestamp;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use x509_parser::parse_x509_certificate;

pub struct Certificates {
    connector: TlsConnector,
}

impl Default for Certificates {
    fn default() -> Self {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

        let config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();

        Self {
            connector: TlsConnector::from(Arc::new(config)),
        }
    }
}

impl Certificates {
    pub async fn expiry(&self, url: &str, limit: Duration) -> Result<Timestamp, String> {
        let url = Url::parse(url).map_err(|error| format!("Invalid URL: {error}"))?;
        let host = url.host_str().ok_or("The URL has no host")?.to_string();
        let port = url.port_or_known_default().unwrap_or(443);
        let server_name = ServerName::try_from(host.clone()).map_err(|error| error.to_string())?;

        let handshake = async {
            let stream = TcpStream::connect((host.as_str(), port))
                .await
                .map_err(|error| format!("Could not connect to {host}:{port}: {error}"))?;

            self.connector
                .connect(server_name, stream)
                .await
                .map_err(|error| format!("TLS handshake failed: {error}"))
        };

        let stream = timeout(limit, handshake)
            .await
            .map_err(|_| format!("Timed out after {} s", limit.as_secs()))??;

        let (_, connection) = stream.get_ref();
        let certificate = connection
            .peer_certificates()
            .and_then(|chain| chain.first())
            .ok_or("The server sent no certificate")?;

        expiry_from_der(certificate).ok_or_else(|| "Could not read the certificate".to_string())
    }
}

pub fn expiry_from_der(der: &[u8]) -> Option<Timestamp> {
    let (_, certificate) = parse_x509_certificate(der).ok()?;

    Timestamp::from_second(certificate.validity().not_after.timestamp()).ok()
}
