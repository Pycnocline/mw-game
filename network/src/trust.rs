//! A private invitation pins the public key of a self-signed server. Public
//! deployments use normal DNS and chain validation. Both paths verify TLS proof
//! of key possession and never accept application bytes during discovery.
use crate::{
    identity::{fingerprint, provider},
    ALPN,
};
use anyhow::{bail, ensure, Result};
use rustls::{
    client::{
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        WebPkiServerVerifier,
    },
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use std::{
    fs,
    io::Write,
    net::SocketAddr,
    path::Path,
    sync::{Arc, OnceLock},
};

#[derive(Clone, Debug)]
pub enum Trust {
    /// No pin yet. Return the observed fingerprint as an error, never connect.
    Inspect,
    Pinned(String),
    Public(String),
}

fn checked_pin(value: &str) -> Result<String> {
    ensure!(
        value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
        "expected a SHA-256 public key fingerprint"
    );
    Ok(value.to_ascii_lowercase())
}

/// Match saved pins to the complete endpoint, including the port. An invitation
/// cannot change an existing binding. Persist only after a successful exchange.
pub fn private_trust(dir: &Path, addr: SocketAddr, invitation: Option<&str>) -> Result<Trust> {
    let supplied = invitation.map(checked_pin).transpose()?;
    match fs::read_to_string(dir.join(pin_file(addr))) {
        Ok(value) => {
            let saved = checked_pin(value.trim())?;
            ensure!(
                supplied.as_ref().is_none_or(|s| s == &saved),
                "invitation conflicts with saved server identity"
            );
            Ok(Trust::Pinned(saved))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(supplied.map_or(Trust::Inspect, Trust::Pinned))
        }
        Err(e) => Err(e.into()),
    }
}

fn pin_file(addr: SocketAddr) -> String {
    format!("{}.pin", addr.to_string().replace(':', "_"))
}

pub fn remember(dir: &Path, addr: SocketAddr, trust: &Trust) -> Result<()> {
    let Trust::Pinned(value) = trust else {
        return Ok(());
    };
    let value = checked_pin(value)?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(tmp, "{value}")?;
    tmp.as_file().sync_all()?;
    if let Err(e) = tmp.persist_noclobber(dir.join(pin_file(addr))) {
        if e.error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e.error.into());
        }
        ensure!(
            matches!(private_trust(dir, addr, Some(&value))?, Trust::Pinned(_)),
            "could not confirm saved identity"
        );
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct Verifier {
    trust: Trust,
    public: Arc<WebPkiServerVerifier>,
    failure: OnceLock<String>,
    seen: OnceLock<String>,
}

impl Verifier {
    pub fn config(trust: Trust) -> Result<(Arc<Self>, ClientConfig, ServerName<'static>)> {
        let name = match &trust {
            Trust::Public(host) => ServerName::try_from(host.clone())?,
            Trust::Pinned(value) => {
                checked_pin(value)?;
                ServerName::try_from("mw.local")?
            }
            Trust::Inspect => ServerName::try_from("mw.local")?,
        };
        let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let public =
            WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider()).build()?;
        let verifier = Arc::new(Self {
            trust,
            public,
            failure: OnceLock::new(),
            seen: OnceLock::new(),
        });
        let mut tls = ClientConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .dangerous()
            .with_custom_certificate_verifier(verifier.clone())
            .with_no_client_auth();
        tls.alpn_protocols = vec![ALPN.to_vec()];
        tls.enable_early_data = false;
        Ok((verifier, tls, name))
    }

    pub fn check(&self) -> Result<()> {
        if let Some(message) = self.failure.get() {
            bail!("{message}");
        }
        Ok(())
    }

    /// `Trust::Inspect` 握手时看到的公钥指纹。
    pub(crate) fn seen(&self) -> Option<String> {
        self.seen.get().cloned()
    }

    fn reject(&self, message: String) -> Error {
        let _ = self.failure.set(message.clone());
        Error::General(message)
    }
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        chain: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let verifier = match &self.trust {
            Trust::Public(_) => self.public.clone(),
            private => {
                let pin =
                    fingerprint(leaf).map_err(|_| self.reject("invalid public key".into()))?;
                let Trust::Pinned(expected) = private else {
                    let _ = self.seen.set(pin.clone());
                    return Err(self.reject(format!(
                        "unconfirmed identity {pin}. Verify with the operator before using --pin"
                    )));
                };
                if !expected.eq_ignore_ascii_case(&pin) {
                    return Err(self.reject("server public key changed, connection refused".into()));
                }
                // Pin the self-signed leaf as the sole trust anchor. Still check
                // validity, purpose, and the private-service name with the library.
                let mut roots = RootCertStore::empty();
                roots
                    .add(leaf.clone())
                    .map_err(|_| self.reject("invalid private certificate".into()))?;
                WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
                    .build()
                    .map_err(|_| self.reject("invalid private trust anchor".into()))?
            }
        };
        verifier
            .verify_server_cert(leaf, chain, name, ocsp, now)
            .map_err(|e| self.reject(format!("server certificate rejected: {e}")))
    }

    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.public.verify_tls12_signature(msg, cert, sig)
    }

    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.public
            .verify_tls13_signature(msg, cert, sig)
            .map_err(|e| self.reject(format!("server signature rejected: {e}")))
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.public.supported_verify_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};

    #[test]
    fn public_verification_requires_the_right_name_even_with_a_trusted_chain() -> Result<()> {
        let mut ca = CertificateParams::new(Vec::<String>::new())?;
        ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let key = KeyPair::generate()?;
        let mut roots = RootCertStore::empty();
        roots.add(ca.self_signed(&key)?.der().clone())?;
        let issuer = Issuer::new(ca, key);
        let leaf = CertificateParams::new(vec!["server.test".into()])?
            .signed_by(&KeyPair::generate()?, &issuer)?;
        let verifier = Verifier {
            trust: Trust::Public("server.test".into()),
            public: WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
                .build()?,
            failure: OnceLock::new(),
            seen: OnceLock::new(),
        };
        let verify = |host: &'static str| {
            verifier.verify_server_cert(
                leaf.der(),
                &[],
                &ServerName::try_from(host).unwrap(),
                &[],
                UnixTime::now(),
            )
        };
        verify("server.test")?;
        verifier.check()?;
        assert!(verify("other.test").is_err());
        assert!(verifier.check().is_err());
        Ok(())
    }
}
