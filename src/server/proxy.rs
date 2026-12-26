use salvo::{
    prelude::*,
    proxy::{preserve_original_host_header_getter, Proxy},
};






/// Anything that names the address the proxy listens on. The port is ignored,
/// the proxy always uses 80 and 443.
///
/// `"0.0.0.0"`, `"::"`, `"192.168.0.2"`, an [`IpAddr`](std::net::IpAddr) or a
/// [`SocketAddr`](std::net::SocketAddr) all work. A string that does not parse
/// is reported by [`ReverseProxy::run`] as [`ProxyError::AddrParseError`].
pub trait IntoListenIp {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError>;
}

impl IntoListenIp for &str {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        let listen = self.trim();
        match listen.parse::<std::net::IpAddr>() {
            Ok(ip) => Ok(ip),
            Err(error) => listen.parse::<std::net::SocketAddr>().map(|addr| addr.ip()).map_err(|_| error),
        }
    }
}

impl IntoListenIp for String {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        self.as_str().into_listen_ip()
    }
}

impl IntoListenIp for &String {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        self.as_str().into_listen_ip()
    }
}

impl IntoListenIp for std::net::IpAddr {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        Ok(self)
    }
}

impl IntoListenIp for std::net::Ipv4Addr {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        Ok(self.into())
    }
}

impl IntoListenIp for std::net::Ipv6Addr {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        Ok(self.into())
    }
}

impl IntoListenIp for std::net::SocketAddr {
    fn into_listen_ip(self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        Ok(self.ip())
    }
}


pub struct ReverseProxy(Result<std::net::IpAddr, std::net::AddrParseError>, Vec<(String, String)>);


impl ReverseProxy {
    
    /// #### bind it to "0.0.0.0" or "some_other_ip" and without an port.
    /// 
    /// http (80) and https (443) will be set
    pub fn new(listen: impl IntoListenIp) -> Self {
        Self(listen.into_listen_ip(), Vec::new())
    }

    /// #### route `domain` to `target`
    /// 
    /// can be chained or called one after another on the same proxy.
    pub fn add_proxy(&mut self, domain: impl Into<String>, target: impl Into<String>) -> &mut Self {
        self.1.push((domain.into(), target.into()));
        self
    }

    /// #### the ip the proxy listens on (80 and 443 are added by [`run`](Self::run))
    pub fn listen_ip(&self) -> Result<std::net::IpAddr, std::net::AddrParseError> {
        self.0.clone()
    }

    /// #### get only the proxy router
    pub fn build(&self) -> Router {
        let mut router = Router::new();
        for (domain, target) in &self.1 {
            let client = Proxy::use_hyper_client(target.to_string()).host_header_getter(preserve_original_host_header_getter);
            router = router.push(Router::new().host(domain).path("{**rest}").goal(client));
        }
        router
    }

    /// #### the domains that were added with [`add_proxy`](Self::add_proxy)
    pub fn domains(&self) -> impl Iterator<Item = &str> {
        self.1.iter().map(|(domain, _)| domain.as_str())
    }

    /// #### run proxy with http (80) and https [2/3] (443)
    /// 
    /// http requests for the proxied domains are redirected to https.
    pub async fn run(
        &self,
        timeout: Option<std::time::Duration>,
        cert_path: impl AsRef<std::path::Path> + Copy,
        keys_path: impl AsRef<std::path::Path> + Copy,
        subject_alt_names: Option<Vec<&str>>,
    ) -> Result<(), ProxyError> {

        let ip = self.listen_ip()?;
        let http_port = std::net::SocketAddr::new(ip, 80);
        let https_port = std::net::SocketAddr::new(ip, 443);

        let config = super::tls::create_rustls_config(cert_path, keys_path, subject_alt_names)?;

        let http_listener = TcpListener::new(http_port);
        let https_listener = TcpListener::new(https_port).rustls(config.clone());

        let acceptor = QuinnListener::new(config.build_quinn_config()?, https_port).join(https_listener).join(http_listener).bind().await;
        let service = Service::new(self.build()).hoop(super::redirect::HttpsRedirect::new(self.domains(), https_port.port()));
        let server = Server::new(acceptor);
        let handle = server.handle();

        tokio::spawn(async move {

            let ctrl_c = async {
                tokio::signal::ctrl_c().await.expect("failed to install Ctrl+C handler");
            };

            #[cfg(unix)]
            let terminate = async {
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("failed to install signal handler").recv().await;
            };

            #[cfg(windows)]
            let terminate = async {
                tokio::signal::windows::ctrl_c().expect("failed to install signal handler").recv().await;
            };

            tokio::select! {
                _ = ctrl_c => tracing::info!("ctrl_c signal received"),
                _ = terminate => tracing::info!("terminate signal received"),
            }

            handle.stop_graceful(timeout.unwrap_or(std::time::Duration::from_secs(10)));

        });

        Ok(server.serve(service).await)
    }


    /// #### run proxy with certificates from Let's Encrypt, http (80) and https [2/3] (443)
    /// 
    /// The certificates are created for every domain from [`add_proxy`](Self::add_proxy)
    /// plus the domains already in `acme`, and renewed by themselves. Port 80 answers the
    /// challenge and redirects everything else to https, so no certificate files are needed.
    /// 
    /// ```ignore
    /// let mut proxy = ReverseProxy::new("0.0.0.0");
    /// proxy.add_proxy("example.dev", "http://127.0.0.1:2222");
    /// 
    /// let mut acme = Acme::new();
    /// acme.contact("admin@example.dev").cache_path("tls/acme");
    /// 
    /// proxy.run_acme(&acme, None).await?;
    /// ```
    #[cfg(feature = "acme")]
    pub async fn run_acme(
        &self,
        acme: &super::Acme,
        timeout: Option<std::time::Duration>,
    ) -> Result<(), ProxyError> {

        let mut acme = acme.clone();
        for domain in self.domains() {
            acme.domain(domain);
        }

        let https_port = std::net::SocketAddr::new(self.listen_ip()?, 443);

        Ok(acme.serve(https_port, self.build(), None, timeout).await?)

    }

}









#[derive(Debug, thiserror::Error)]
pub enum ProxyError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Fmt(#[from] std::fmt::Error),
    #[error(transparent)]
    SalvoError(#[from] salvo::Error),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
    #[error(transparent)]
    AddrParseError(#[from] std::net::AddrParseError),
    
    #[error(transparent)]
    TlsServerError(#[from] super::tls::TlsServerError),

    #[cfg(feature = "acme")]
    #[error(transparent)]
    AcmeError(#[from] super::acme::AcmeError),
}