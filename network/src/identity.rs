//! Server identity shared by both encrypted transports. Account policy is independent.
use anyhow::{anyhow, ensure, Result};
use aws_lc_rs::digest::{digest, SHA256};
use rcgen::{CertificateParams, DnType, KeyPair};
use rustls::{
    pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer},
    server::ParsedCertificate,
    sign::{CertifiedKey, SingleCertAndKey},
    ServerConfig,
};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::{fmt::Write as _, fs, io::Write as _, path::Path, sync::Arc};

const IDENTITY_FILE: &str = "identity.pem";

pub(crate) fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// Pin the public key so renewing a certificate with the same key preserves trust.
pub fn fingerprint(leaf: &CertificateDer<'_>) -> Result<String> {
    let spki = ParsedCertificate::try_from(leaf)?.subject_public_key_info();
    let mut hex = String::with_capacity(64);
    for byte in digest(&SHA256, spki.as_ref()).as_ref() {
        write!(&mut hex, "{byte:02x}")?;
    }
    Ok(hex)
}

pub struct Identity {
    resolver: Arc<SingleCertAndKey>,
    pin: String,
}

impl Identity {
    /// Use a private server directory. On systems with ACLs the generated file
    /// inherits the directory's access policy.
    pub fn load_or_create(dir: &Path) -> Result<Self> {
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        builder.mode(0o700);
        builder.recursive(true).create(dir)?;
        let directory = dir.symlink_metadata()?;
        ensure!(directory.is_dir(), "expected an identity directory");
        #[cfg(unix)]
        ensure!(
            directory.permissions().mode() & 0o022 == 0,
            "identity directory must not be writable by others"
        );

        let path = dir.join(IDENTITY_FILE);
        if !path.try_exists()? {
            let key = KeyPair::generate()?;
            let mut params = CertificateParams::new(vec!["mw.local".to_owned()])?;
            params
                .distinguished_name
                .push(DnType::CommonName, "mw.local");
            let cert = params.self_signed(&key)?;

            // Publish both parts together. A concurrent creator must never
            // replace the established identity, even if the file is corrupt.
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            file.write_all(cert.pem().as_bytes())?;
            file.write_all(key.serialize_pem().as_bytes())?;
            file.as_file().sync_all()?;
            file.persist_noclobber(&path)?;
            #[cfg(unix)]
            fs::File::open(dir)?.sync_all()?;
        }

        let metadata = path.symlink_metadata()?;
        ensure!(metadata.is_file(), "expected a regular identity file");
        #[cfg(unix)]
        ensure!(
            metadata.permissions().mode() & 0o077 == 0,
            "identity file must be private to its owner"
        );
        Self::from_pem(&path, &path)
    }

    /// Import an administrator-managed, leaf-first certificate chain and key.
    /// Never include PEM parser input in an error.
    pub fn from_pem(chain: &Path, key: &Path) -> Result<Self> {
        let certs = CertificateDer::pem_file_iter(chain)
            .map_err(|_| anyhow!("cannot open certificate chain"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| anyhow!("invalid certificate chain"))?;
        let key =
            PrivateKeyDer::from_pem_file(key).map_err(|_| anyhow!("cannot load private key"))?;
        let pair = CertifiedKey::from_der(certs, key, &provider())?;
        let pin = fingerprint(pair.end_entity_cert()?)?;
        Ok(Self {
            resolver: Arc::new(SingleCertAndKey::from(pair)),
            pin,
        })
    }

    pub fn fingerprint(&self) -> String {
        self.pin.clone()
    }

    pub fn server_config(&self, alpn: &[u8]) -> Result<ServerConfig> {
        let mut config = ServerConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])?
            .with_no_client_auth()
            .with_cert_resolver(self.resolver.clone());
        config.alpn_protocols = vec![alpn.to_vec()];
        config.max_early_data_size = 0;
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn restart_preserves_private_identity_and_protocol() -> Result<()> {
        let home = tempdir()?;
        let dir = home.path().join("server one");
        let first = Identity::load_or_create(&dir)?;
        let pin = first.fingerprint();
        assert_eq!(pin.len(), 64);
        assert!(pin
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        assert_eq!(Identity::load_or_create(&dir)?.fingerprint(), pin);
        let config = first.server_config(crate::ALPN)?;
        assert_eq!(config.alpn_protocols, vec![crate::ALPN.to_vec()]);
        assert_eq!(config.max_early_data_size, 0);
        assert_ne!(
            Identity::load_or_create(&home.path().join("second"))?.fingerprint(),
            pin
        );
        Ok(())
    }

    #[test]
    fn concurrent_creation_cannot_publish_two_keys() -> Result<()> {
        let home = tempdir()?;
        let dir = home.path().join("concurrent");
        let results = std::thread::scope(|scope| {
            let first = scope.spawn(|| Identity::load_or_create(&dir));
            let second = scope.spawn(|| Identity::load_or_create(&dir));
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert!(results.iter().any(Result::is_ok));
        let pin = Identity::load_or_create(&dir)?.fingerprint();
        for identity in results.into_iter().flatten() {
            assert_eq!(identity.fingerprint(), pin);
        }
        Ok(())
    }

    #[test]
    fn corrupt_identity_is_never_replaced() -> Result<()> {
        let home = tempdir()?;
        let dir = home.path().join("server");
        Identity::load_or_create(&dir)?;
        let path = dir.join(IDENTITY_FILE);
        fs::write(&path, b"truncated")?;
        assert!(Identity::load_or_create(&dir).is_err());
        assert_eq!(fs::read(path)?, b"truncated");
        Ok(())
    }

    #[test]
    fn import_requires_matching_key_and_pins_spki_across_renewal() -> Result<()> {
        let dir = tempdir()?;
        let chain = dir.path().join("chain.pem");
        let key = dir.path().join("key.pem");
        let pair = KeyPair::generate()?;
        let mut params = CertificateParams::new(vec!["mw.local".to_owned()])?;
        fs::write(&key, pair.serialize_pem())?;
        fs::write(&chain, params.self_signed(&pair)?.pem())?;
        let pin = Identity::from_pem(&chain, &key)?.fingerprint();
        params.serial_number = Some(42u64.into());
        fs::write(&chain, params.self_signed(&pair)?.pem())?;
        assert_eq!(Identity::from_pem(&chain, &key)?.fingerprint(), pin);
        fs::write(&key, KeyPair::generate()?.serialize_pem())?;
        assert!(Identity::from_pem(&chain, &key).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn generated_key_is_owner_only_and_rejects_broader_access() -> Result<()> {
        let home = tempdir()?;
        let dir = home.path().join("private");
        Identity::load_or_create(&dir)?;
        let path = dir.join(IDENTITY_FILE);
        assert_eq!(dir.metadata()?.permissions().mode() & 0o777, 0o700);
        assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?;
        assert!(Identity::load_or_create(&dir).is_err());
        Ok(())
    }
}
