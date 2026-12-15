use axum_server::tls_rustls::RustlsConfig;
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose,
    IsCa, KeyPair, KeyUsagePurpose, SanType,
};
use std::fs;
use std::net::IpAddr;
use std::path::PathBuf;

pub struct TlsArtifacts {
    pub config: RustlsConfig,
    pub ca_cert_path: PathBuf,
    pub ca_cert_pem: String,
}

fn cert_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));

    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));

    base.join("webpad").join("certs")
}

fn load_or_create_ca(dir: &PathBuf) -> Result<(rcgen::Certificate, KeyPair, String), String> {
    let ca_crt_path = dir.join("ca.crt");
    let ca_key_path = dir.join("ca.key");

    let mut ca_params = CertificateParams::default();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "WebPad Local CA");
    dn.push(DnType::OrganizationName, "WebPad");
    ca_params.distinguished_name = dn;

    if ca_crt_path.exists() && ca_key_path.exists() {
        let key_pem = fs::read_to_string(&ca_key_path)
            .map_err(|e| format!("Failed reading CA key: {e}"))?;
        let crt_pem = fs::read_to_string(&ca_crt_path)
            .map_err(|e| format!("Failed reading CA cert: {e}"))?;
        let ca_key =
            KeyPair::from_pem(&key_pem).map_err(|e| format!("Failed parsing CA key: {e}"))?;
        let ca_cert = ca_params
            .self_signed(&ca_key)
            .map_err(|e| format!("Failed reconstructing CA cert: {e}"))?;
        return Ok((ca_cert, ca_key, crt_pem));
    }

    let ca_key = KeyPair::generate().map_err(|e| format!("Failed generating CA key: {e}"))?;
    let ca_cert = ca_params
        .self_signed(&ca_key)
        .map_err(|e| format!("Failed signing CA cert: {e}"))?;
    let crt_pem = ca_cert.pem();

    fs::write(&ca_crt_path, &crt_pem).map_err(|e| format!("Failed writing CA cert: {e}"))?;
    fs::write(&ca_key_path, ca_key.serialize_pem())
        .map_err(|e| format!("Failed writing CA key: {e}"))?;

    Ok((ca_cert, ca_key, crt_pem))
}

pub async fn ensure_tls_config(lan_ip: &str) -> Result<TlsArtifacts, String> {
    let dir = cert_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Failed creating cert dir: {e}"))?;

    let (ca_cert, ca_key, ca_cert_pem) = load_or_create_ca(&dir)?;
    let ca_cert_path = dir.join("ca.crt");
    let srv_crt_path = dir.join("server.crt");
    let srv_key_path = dir.join("server.key");
    let ip_marker_path = dir.join("last_ip.txt");

    let needs_regen = !srv_crt_path.exists()
        || !srv_key_path.exists()
        || fs::read_to_string(&ip_marker_path).ok().as_deref() != Some(lan_ip);

    if needs_regen {
        let mut srv_params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, lan_ip);
        srv_params.distinguished_name = dn;
        srv_params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyEncipherment,
        ];
        srv_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        srv_params.subject_alt_names = vec![
            SanType::DnsName("localhost".try_into().map_err(|e| format!("{e}"))?),
            SanType::IpAddress(IpAddr::from([127, 0, 0, 1])),
        ];
        if let Ok(ip) = lan_ip.parse::<IpAddr>() {
            srv_params.subject_alt_names.push(SanType::IpAddress(ip));
        }

        let srv_key =
            KeyPair::generate().map_err(|e| format!("Failed generating server key: {e}"))?;
        let srv_cert = srv_params
            .signed_by(&srv_key, &ca_cert, &ca_key)
            .map_err(|e| format!("Failed signing server cert: {e}"))?;

        fs::write(&srv_crt_path, srv_cert.pem())
            .map_err(|e| format!("Failed writing server cert: {e}"))?;
        fs::write(&srv_key_path, srv_key.serialize_pem())
            .map_err(|e| format!("Failed writing server key: {e}"))?;
        let _ = fs::write(&ip_marker_path, lan_ip);
    }

    let config = RustlsConfig::from_pem_file(&srv_crt_path, &srv_key_path)
        .await
        .map_err(|e| format!("Failed loading TLS config: {e}"))?;

    Ok(TlsArtifacts {
        config,
        ca_cert_path,
        ca_cert_pem,
    })
}
