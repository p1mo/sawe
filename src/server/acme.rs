use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use salvo::acme::{LETS_ENCRYPT_PRODUCTION, LETS_ENCRYPT_STAGING};
use salvo::catcher::Catcher;
use salvo::prelude::*;
use salvo::server::ServerHandle;
use tokio::signal;

use super::redirect::HttpsRedirect;


/// How the certificate authority proves that you own the domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AcmeChallenge {
    /// Let's Encrypt calls `http://domain/.well-known/acme-challenge/..` on port 80 (default).
    #[default]
    Http01,
    /// Let's Encrypt connects to port 443 and asks for the `acme-tls/1` protocol.
    /// Needs no port 80, but does not work behind something that ends TLS for you.
    TlsAlpn01,
}


/// # Automatic certificates (ACME, Let's Encrypt)
///
/// Gets and renews a certificate for every domain, serves https (http/1.1, http/2
/// on tcp and http/3 on quic) on one port and redirects http on another.
///
/// Works with any router, not only with [`WebServer`](crate::WebServer) and
/// [`ReverseProxy`](crate::ReverseProxy):
///
/// ```ignore
/// let mut acme = Acme::new();
/// acme.contact("admin@example.dev")
///     .cache_path("tls/acme")
///     .domain("example.dev");
///
/// acme.serve("0.0.0.0:443".parse()?, router, None, None).await?;
/// ```
///
/// The domains must already point to this machine. Use [`staging`](Self::staging)
/// while testing, the production servers block you for a while after a few failures.
///
/// Certificates are kept in `cache_path` (default `acme`). Keep that folder, a new
/// one means a new certificate on every restart.
#[derive(Debug, Clone)]
pub struct Acme {
    contacts: Vec<String>,
    domains: Vec<String>,
    cache_path: PathBuf,
    staging: bool,
    challenge: AcmeChallenge,
    http_port: u16,
    directory: Option<(String, String)>,
}

impl Default for Acme {
    fn default() -> Self {
        Self::new()
    }
}

impl Acme {

    pub fn new() -> Self {
        Self {
            contacts: Vec::new(),
            domains: Vec::new(),
            cache_path: PathBuf::from("acme"),
            staging: false,
            challenge: AcmeChallenge::default(),
            http_port: 80,
            directory: None,
        }
    }

    /// #### e-mail for expiry warnings from the authority
    pub fn contact(&mut self, email: impl Into<String>) -> &mut Self {
        self.contacts.push(email.into());
        self
    }

    /// #### domain to get a certificate for
    /// 
    /// [`ReverseProxy::run_acme`](crate::ReverseProxy::run_acme) adds the proxied domains itself.
    pub fn domain(&mut self, domain: impl Into<String>) -> &mut Self {
        self.domains.push(domain.into());
        self
    }

    /// #### folder for account key and certificates (default `acme`)
    pub fn cache_path(&mut self, path: impl Into<PathBuf>) -> &mut Self {
        self.cache_path = path.into();
        self
    }

    /// #### use the Let's Encrypt test servers (certificates are not trusted by browsers)
    pub fn staging(&mut self, staging: bool) -> &mut Self {
        self.staging = staging;
        self
    }

    /// #### another authority than Let's Encrypt (ZeroSSL, a local Pebble, ...)
    ///
    /// `name` keeps its certificates apart in the cache, `url` is the ACME directory.
    pub fn directory(&mut self, name: impl Into<String>, url: impl Into<String>) -> &mut Self {
        self.directory = Some((name.into(), url.into()));
        self
    }

    pub fn challenge(&mut self, challenge: AcmeChallenge) -> &mut Self {
        self.challenge = challenge;
        self
    }

    /// #### port for the http redirect and the http-01 challenge (default 80)
    ///
    /// The authority always asks on 80, change it only if something forwards 80 to it.
    pub fn http_port(&mut self, port: u16) -> &mut Self {
        self.http_port = port;
        self
    }

    /// The configured domains, trimmed, lowercase and without duplicates.
    pub fn domains(&self) -> Vec<String> {
        let mut domains: Vec<String> = Vec::new();
        for domain in &self.domains {
            let domain = domain.trim().trim_end_matches('.').to_ascii_lowercase();
            if !domain.is_empty() && !domains.contains(&domain) {
                domains.push(domain);
            }
        }
        domains
    }

    /// #### get the certificates and serve `router`
    ///
    /// https on `https` (tcp and quic), http redirect and challenge on the same ip with
    /// [`http_port`](Self::http_port). Returns when the server was stopped with Ctrl+C or
    /// SIGTERM, after waiting `timeout` (default 10 seconds) for running requests.
    ///
    /// The first start waits until the certificates are issued. If the authority
    /// refuses, the error is only logged and the server starts without a usable
    /// certificate, so read the log on the first run.
    pub async fn serve(
        &self,
        https: SocketAddr,
        router: Router,
        catcher: Option<Catcher>,
        timeout: Option<Duration>,
    ) -> Result<(), AcmeError> {

        let domains = self.domains();
        if domains.is_empty() {
            return Err(AcmeError::NoDomains);
        }

        let http = SocketAddr::new(https.ip(), self.http_port);
        let (name, url) = match &self.directory {
            Some((name, url)) => (name.as_str(), url.as_str()),
            None if self.staging => ("letsencrypt-staging", LETS_ENCRYPT_STAGING),
            None => ("letsencrypt", LETS_ENCRYPT_PRODUCTION),
        };

        let mut challenge_router = Router::new();
        let mut listener = TcpListener::new(https)
            .acme()
            .directory(name.to_owned(), url.to_owned())
            .cache_path(self.cache_path.clone())
            .domains(domains.clone());

        for contact in &self.contacts {
            listener = listener.add_contact(contact.clone());
        }

        listener = match self.challenge {
            AcmeChallenge::Http01 => listener.http01_challenge(&mut challenge_router),
            AcmeChallenge::TlsAlpn01 => listener.tls_alpn01_challenge(),
        };

        // http has to be up before the certificates are requested: http-01 is answered here.
        // the redirect goes last, it would swallow the challenge.
        let http_router = challenge_router.push(Router::with_path("{**rest}").goal(HttpsRedirect::new(&domains, https.port())));
        let http_server = Server::new(TcpListener::new(http).try_bind().await?);
        let http_handle = http_server.handle();
        let http_task = tokio::spawn(http_server.serve(Service::new(http_router)));

        let acceptor = match listener.quinn(https).try_bind().await {
            Ok(acceptor) => acceptor,
            Err(error) => {
                http_handle.stop_forceful();
                return Err(error.into());
            }
        };

        let service = Service::new(router);
        let service = match catcher {
            Some(catcher) => service.catcher(catcher),
            None => service,
        };

        let https_server = Server::new(acceptor);
        shutdown_on_signal(vec![https_server.handle(), http_handle], timeout);

        let (_, http_result) = tokio::join!(https_server.serve(service), http_task);
        http_result?;

        Ok(())

    }

}


/// Stops all servers on Ctrl+C or SIGTERM, running requests get `timeout` (default 10 seconds).
pub(crate) fn shutdown_on_signal(handles: Vec<ServerHandle>, timeout: Option<Duration>) {

    tokio::spawn(async move {

        let ctrl_c = async {
            signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
        };

        #[cfg(unix)]
        let terminate = async {
            signal::unix::signal(signal::unix::SignalKind::terminate()).expect("failed to install signal handler").recv().await;
        };

        #[cfg(windows)]
        let terminate = async {
            signal::windows::ctrl_c().expect("failed to install signal handler").recv().await;
        };

        tokio::select! {
            _ = ctrl_c => tracing::info!("ctrl_c signal received"),
            _ = terminate => tracing::info!("terminate signal received"),
        }

        for handle in handles {
            handle.stop_graceful(timeout.unwrap_or(Duration::from_secs(10)));
        }

    });

}


#[derive(Debug, thiserror::Error)]
pub enum AcmeError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    SalvoError(#[from] salvo::Error),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
    #[error("no domain to get a certificate for")]
    NoDomains,
}
