//! Supervictor device firmware library for ESP32-family chips (ESP32 /
//! ESP32-C3), primarily the Olimex ESP32-POE-ISO and ESP32-POE2.
//!
//! A `no_std` embedded firmware crate built on the Embassy async runtime:
//! mTLS-secured telemetry uplink over wired Ethernet or WiFi, A/B OTA
//! updates, and an ESP-NOW side channel for the mesh.

#![no_std]

#[cfg(all(
    feature = "embedded",
    not(any(
        feature = "chip-esp32",
        feature = "chip-esp32c3",
        feature = "chip-esp32s3",
        feature = "chip-esp32p4",
        feature = "chip-esp32s31"
    ))
))]
compile_error!(
    "embedded builds need a chip: --features chip-esp32 (target xtensa-esp32-none-elf), chip-esp32c3 (target riscv32imc-unknown-none-elf), chip-esp32s3 (target xtensa-esp32s3-none-elf), chip-esp32p4 or chip-esp32s31 (both target riscv32imafc-unknown-none-elf); `ethernet` implies chip-esp32, `board-p4-eth` implies chip-esp32p4, `board-s31-poe` implies chip-esp32s31"
);
#[cfg(any(
    all(feature = "chip-esp32", feature = "chip-esp32c3"),
    all(feature = "chip-esp32", feature = "chip-esp32s3"),
    all(feature = "chip-esp32c3", feature = "chip-esp32s3"),
    all(
        feature = "chip-esp32p4",
        any(
            feature = "chip-esp32",
            feature = "chip-esp32c3",
            feature = "chip-esp32s3"
        )
    ),
    all(
        feature = "chip-esp32s31",
        any(
            feature = "chip-esp32",
            feature = "chip-esp32c3",
            feature = "chip-esp32s3",
            feature = "chip-esp32p4"
        )
    )
))]
compile_error!(
    "chip-esp32, chip-esp32c3, chip-esp32s3, chip-esp32p4 and chip-esp32s31 are mutually exclusive — pick one"
);

/// Board support (Olimex ESP32-POE-ISO / POE2 pin maps, APLL math, RMII bring-up).
pub mod board;
/// HTTP error types for request/response handling.
pub mod error;
/// Domain models for device-to-cloud communication.
pub mod models;
/// Networking primitives: HTTP, DNS, TLS, the wired/radio interfaces.
pub mod network;
/// Over-the-air update: manifest, download framing, slot installer, boot
/// policy (host-testable core) and the flash/bootloader glue (embedded).
pub mod ota;
/// Runtime settings (network, endpoint, device id) in the `nvs` partition:
/// the record format (host-testable) and the flash glue (embedded).
pub mod settings;

/// Embassy async application tasks (WiFi, networking, main loop).
#[cfg(feature = "embedded")]
pub mod app;
/// Compile-time configuration constants (timings, buffer sizes, endpoints).
#[cfg(feature = "embedded")]
pub mod config;
