/// DNS response builder (host-tested; the captive-portal task is gone).
pub mod dns;
/// ESP-NOW beacon + listener beside the wired uplink (coexistence spike).
#[cfg(feature = "espnow")]
pub mod espnow;
/// Wired Ethernet uplink (EMAC + LAN8710A) for the ESP32-POE-ISO.
#[cfg(feature = "ethernet")]
pub mod ethernet;
/// Wired Ethernet uplink (EMAC + IP101GRI) on esp-hal's own driver: the
/// Waveshare ESP32-P4-ETH, and the Helmsman node-s31-poe, which carries the
/// same PHY circuit on the ESP32-S31 (the module keeps its first board's name).
#[cfg(any(feature = "board-p4-eth", feature = "board-s31-poe"))]
pub mod ethernet_p4;
/// HTTP request building and response parsing (no_std, zero-alloc).
pub mod http;
/// Provisioning portal: the board as an access point serving one form
/// (page, DHCP, passphrase derivation host-tested; the tasks on `wifi`).
pub mod portal;
/// HTTP request parsing / response building for a device-side server.
pub mod server;
/// Station configuration for a stored SSID / password pair. esp-radio
/// rejects an over-long SSID (32 bytes) or password (64) instead of
/// truncating it, so this is fallible. The method is the join threshold
/// the radio has always used here (WPA2-Personal).
#[cfg(feature = "wifi")]
pub fn station_config(
    ssid: &str,
    password: &str,
) -> Result<esp_radio::wifi::sta::StationConfig, esp_radio::wifi::WifiError> {
    use esp_radio::wifi::{sta::StationConfig, AuthenticationMethodConfig};
    Ok(StationConfig::default()
        .with_ssid(ssid.try_into()?)
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            password.try_into()?,
        )))
}
/// mTLS certificate loading for esp-mbedtls.
#[cfg(feature = "embedded")]
pub mod tls;
