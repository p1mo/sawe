use std::collections::HashSet;

use salvo::prelude::*;


/// Redirects plain http requests to https, but only for hosts it was given.
///
/// Salvo's `ForceHttps` does not redirect unless it is told to trust the `Host`
/// header, and trusting it lets anyone steer the redirect to any host. This one
/// answers `404` for hosts that are not in the list and builds the target from
/// the listed name, not from the header.
///
/// Use it as a hoop (https requests pass through) or as the goal of a router.
pub(crate) struct HttpsRedirect {
    hosts: HashSet<String>,
    https_port: u16,
}

impl HttpsRedirect {

    pub(crate) fn new(hosts: impl IntoIterator<Item = impl AsRef<str>>, https_port: u16) -> Self {
        Self {
            hosts: hosts.into_iter().map(|host| host.as_ref().trim().trim_end_matches('.').to_ascii_lowercase()).collect(),
            https_port,
        }
    }

    /// `Host: Example.dev:80` -> `example.dev`, `None` for a missing or bracketed (IPv6) host.
    fn host_name(host: &str) -> Option<String> {
        if host.is_empty() || host.starts_with('[') {
            return None;
        }
        let name = match host.rsplit_once(':') {
            Some((name, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => name,
            Some(_) => return None,
            None => host,
        };
        Some(name.trim_end_matches('.').to_ascii_lowercase())
    }

}

#[async_trait]
impl Handler for HttpsRedirect {

    async fn handle(&self, req: &mut Request, _depot: &mut Depot, res: &mut Response, ctrl: &mut FlowCtrl) {

        if req.scheme() == &salvo::http::uri::Scheme::HTTPS {
            return;
        }

        let host = req
            .header::<String>(salvo::http::header::HOST)
            .or_else(|| req.uri().authority().map(|authority| authority.as_str().to_owned()))
            .as_deref()
            .and_then(Self::host_name)
            .filter(|host| self.hosts.contains(host));

        ctrl.skip_rest();

        let Some(host) = host else {
            res.render(StatusError::not_found());
            return;
        };

        let path = req.uri().path_and_query().map(|p| p.as_str()).unwrap_or("/");
        let target = match self.https_port {
            443 => format!("https://{host}{path}"),
            port => format!("https://{host}:{port}{path}"),
        };

        res.render(Redirect::permanent(target));

    }

}
