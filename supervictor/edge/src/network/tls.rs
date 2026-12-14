use core::ffi::CStr;
use esp_println::println;
use mbedtls_rs::{Certificate, ClientSessionConfig, Credentials, PrivateKey, TlsVersion, X509};

/// The device's own certificate as baked in, for anything that needs to
/// show or derive from it (the portal's passphrase is its fingerprint).
pub const CLIENT_CERT_PEM: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../",
    env!("CERT_PATH"),
    "devices/",
    env!("DEVICE_NAME"),
    "/client.pem"
));

/// Load CA chain, client certificate, and private key from compile-time paths
/// and return a configured mTLS session config. `server_name` is the host
/// the certificate must be issued for — the settings record's for the
/// uplink, a candidate's while the portal verifies it.
pub fn load_certificates(server_name: &CStr) -> ClientSessionConfig<'_> {
    // CA chain — null-terminated PEM wrapped as CStr.
    // Paths are anchored to the crate manifest (…/supervictor/edge) so builds
    // are cwd-independent: CERT_PATH is repo-root-relative, e.g. "certs/".
    let ca_chain_pem = concat!(
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../",
            env!("CERT_PATH"),
            env!("CA_PATH")
        )),
        "\0"
    );
    let ca_chain_cstr = unsafe { CStr::from_bytes_with_nul_unchecked(ca_chain_pem.as_bytes()) };

    let ca_chain = match Certificate::new(X509::PEM(ca_chain_cstr)) {
        Ok(cert) => {
            println!("[TLS] CA chain loaded ({} bytes)", ca_chain_pem.len());
            Some(cert)
        }
        Err(e) => {
            println!(
                "[TLS] ERROR: Failed to parse CA chain ({}{}): {:?}",
                env!("CERT_PATH"),
                env!("CA_PATH"),
                e
            );
            None
        }
    };

    // Client certificate
    let client_cert_pem = concat!(
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../",
            env!("CERT_PATH"),
            "devices/",
            env!("DEVICE_NAME"),
            "/client.pem"
        )),
        "\0"
    );
    let client_cert_cstr =
        unsafe { CStr::from_bytes_with_nul_unchecked(client_cert_pem.as_bytes()) };

    // Client private key
    let client_key_pem = concat!(
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../",
            env!("CERT_PATH"),
            "devices/",
            env!("DEVICE_NAME"),
            "/client.key"
        )),
        "\0"
    );
    let client_key_cstr = unsafe { CStr::from_bytes_with_nul_unchecked(client_key_pem.as_bytes()) };

    let creds = match (
        Certificate::new(X509::PEM(client_cert_cstr)),
        PrivateKey::new(X509::PEM(client_key_cstr), None),
    ) {
        (Ok(cert), Ok(key)) => {
            println!(
                "[TLS] Client cert loaded ({} bytes), key loaded ({} bytes)",
                client_cert_pem.len(),
                client_key_pem.len()
            );
            Some(Credentials {
                certificate: cert,
                private_key: key,
            })
        }
        (Err(e), _) => {
            println!(
                "[TLS] ERROR: Failed to parse client cert (devices/{}/client.pem): {:?}",
                env!("DEVICE_NAME"),
                e
            );
            None
        }
        (_, Err(e)) => {
            println!(
                "[TLS] ERROR: Failed to parse client key (devices/{}/client.key): {:?}",
                env!("DEVICE_NAME"),
                e
            );
            None
        }
    };

    ClientSessionConfig {
        ca_chain,
        authentication: creds.map(Into::into),
        server_name: Some(server_name),
        min_version: match option_env!("TLS_VERSION") {
            Some("1.3") => TlsVersion::Tls1_3,
            _ => TlsVersion::Tls1_2,
        },
        ..ClientSessionConfig::new()
    }
}

/// The ESP32-P4's hardware RNG, presented to mbedtls as its random source.
///
/// **Not yet a true random number generator.** esp-hal 1.2 has no `Trng`
/// for the P4 (`rng.trng_supported = false`): nothing here turns on the
/// SAR-ADC entropy source that ESP-IDF's `bootloader_random_enable()` does
/// and that Espressif names as the condition for true random output on
/// this chip. Until that routine is ported and proven on a board, a P4
/// build is for the bench and staging, not for production
/// (docs/OTA.md, "ESP32-P4"). The wrapper exists so that gap has one name
/// to grep for.
#[cfg(feature = "chip-esp32p4")]
pub struct UnseededHardwareRng(esp_hal::rng::Rng);

#[cfg(feature = "chip-esp32p4")]
impl UnseededHardwareRng {
    /// Wrap the hardware RNG.
    pub fn new() -> Self {
        Self(esp_hal::rng::Rng::new())
    }
}

#[cfg(feature = "chip-esp32p4")]
impl Default for UnseededHardwareRng {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "chip-esp32p4")]
impl rand_core::TryRng for UnseededHardwareRng {
    type Error = core::convert::Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(self.0.random())
    }
    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        let mut bytes = [0; 8];
        self.0.read(&mut bytes);
        Ok(u64::from_le_bytes(bytes))
    }
    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        self.0.read(dst);
        Ok(())
    }
}

#[cfg(feature = "chip-esp32p4")]
impl rand_core::TryCryptoRng for UnseededHardwareRng {}
