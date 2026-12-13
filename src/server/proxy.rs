use salvo::{
    prelude::*,
    proxy::{preserve_original_host_header_getter, Proxy},
};






pub struct ReverseProxy(std::net::SocketAddr, Vec<(String, String)>);


impl ReverseProxy {
    
    /// #### bind it to "0.0.0.0" or "some_other_ip" and without an port.
    /// 
    /// http (80) and https (443) will be set
    pub fn new(listen: std::net::SocketAddr) -> Self {
        Self(listen.into(), Vec::new())
    }

    pub fn add_proxy(mut self, domain: impl Into<String>, target: impl Into<String>) -> Self {
        self.1.push((domain.into(), target.into()));
        self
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

    /// #### run proxy with http (80) and https [2/3] (443)
    pub async fn run(
        self,
        timeout: Option<std::time::Duration>,
        cert_path: impl AsRef<std::path::Path> + Copy,
        keys_path: impl AsRef<std::path::Path> + Copy,
        subject_alt_names: Option<Vec<&str>>,
    ) -> Result<(), ProxyError> {

        let http_port = {
            let mut addr = self.0;
            addr.set_port(80);
            addr
        };

        let https_port = {
            let mut addr = self.0;
            addr.set_port(433);
            addr
        };

        let config = super::tls::create_rustls_config(cert_path, keys_path, subject_alt_names)?;

        let http_listener = TcpListener::new(http_port);
        let https_listener = TcpListener::new(https_port).rustls(config.clone());

        let acceptor = QuinnListener::new(config.build_quinn_config().unwrap(), https_port).join(https_listener).join(http_listener).bind().await;
        let service = Service::new(self.build()).hoop(ForceHttps::new().https_port(https_port.port()));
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
}