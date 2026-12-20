use salvo::conn::rustls::{Keycert, RustlsConfig};

use rcgen::{generate_simple_self_signed, CertifiedKey};


static DEFAULT_HOSTS: &[&str] = &[ "localhost", "127.0.0.1", "0.0.0.0", "::1", "::" ];



pub fn generate_or_load_self_signed(
    cert_path: impl AsRef<std::path::Path> + Copy,
    keys_path: impl AsRef<std::path::Path> + Copy,
    subject_alt_names: Option<Vec<&str>>
) -> Result<(Vec<u8>, Vec<u8>), TlsServerError> {

    let k_path = keys_path.as_ref();
    let c_path = cert_path.as_ref();

    let k_dir = k_path.parent().unwrap();
    let c_dir = c_path.parent().unwrap();
    
    if !k_dir.exists() {
        std::fs::create_dir_all(k_dir)?;
    }
    
    if !c_dir.exists() {
        std::fs::create_dir_all(c_dir)?;
    }

    if !k_path.exists() && !c_path.exists() {
        let CertifiedKey { cert, signing_key } = generate_simple_self_signed(
            subject_alt_names
                .unwrap_or(DEFAULT_HOSTS.to_vec())
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<String>>()
        )?;
        std::fs::write(&k_path, signing_key.serialize_pem())?;
        std::fs::write(&c_path, cert.pem())?;
    }

    Ok((std::fs::read(c_path)?, std::fs::read(k_path)?))

}



pub fn create_rustls_config(
    cert_path: impl AsRef<std::path::Path> + Copy,
    keys_path: impl AsRef<std::path::Path> + Copy,
    subject_alt_names: Option<Vec<&str>>
) -> Result<RustlsConfig, TlsServerError> {

    let tls = generate_or_load_self_signed(cert_path, keys_path, subject_alt_names)?;

    Ok(RustlsConfig::new(Keycert::new().cert(tls.0).key(tls.1)))

}





#[derive(Debug, thiserror::Error)]
pub enum TlsServerError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Rcgen(#[from] rcgen::Error),
    #[error(transparent)]
    Fmt(#[from] std::fmt::Error),
    #[error(transparent)]
    SalvoError(#[from] salvo::Error),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
}