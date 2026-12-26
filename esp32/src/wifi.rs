//! Joining the network baked in at build time, for steps 1 to 4. (Step 5 gets
//! its networks over Bluetooth instead, so it builds without this.)

use std::ffi::CString;
use std::net::Ipv4Addr;

use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::nvs::EspDefaultNvsPartition;
use esp_idf_svc::sntp::EspSntp;
use esp_idf_svc::sys::{
    esp, esp_eap_client_set_ca_cert, esp_eap_client_set_domain_name, esp_eap_client_set_identity,
    esp_eap_client_set_password, esp_eap_client_set_ttls_phase2_method,
    esp_eap_client_set_username, esp_eap_ttls_phase2_types_ESP_EAP_TTLS_PHASE2_PAP,
    esp_wifi_sta_enterprise_enable,
};
use esp_idf_svc::wifi::{AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi};
use log::info;

use crate::sync_clock;

/// `SSID:PASSWORD`, set when building: `WIFI_CONFIG='SSID:PASSWORD' cargo run --release`.
/// For an open network, just `SSID`.
const WIFI_CONFIG: &str = match option_env!("WIFI_CONFIG") {
    Some(value) => value,
    None => {
        panic!("WIFI_CONFIG is not set. Build with WIFI_CONFIG='SSID:PASSWORD' cargo run --release")
    }
};

/// The username for WPA2-Enterprise (EAP-TTLS with PAP). Unset for a personal or open network.
const WIFI_EAP_IDENTITY: Option<&str> = option_env!("WIFI_EAP_IDENTITY");

/// The name the RADIUS server's certificate must carry, such as `radius.c3noc.net`.
const WIFI_EAP_DOMAIN: Option<&str> = option_env!("WIFI_EAP_DOMAIN");

// ESP-IDF keeps this pointer instead of copying, and mbedtls needs the PEM NUL-terminated.
static EAP_CA_CERT: &str = concat!(include_str!("isrg_root_x1.pem"), "\0");

/// A joined WiFi network. Keep it alive: dropping it disconnects.
pub struct Wifi {
    _wifi: BlockingWifi<EspWifi<'static>>,
    _sntp: EspSntp<'static>,
    pub ip: Ipv4Addr,
}

/// Join the network from `WIFI_CONFIG` and set the clock via SNTP.
pub fn connect_wifi(
    modem: Modem<'static>,
    sys_loop: EspSystemEventLoop,
    nvs: EspDefaultNvsPartition,
) -> Wifi {
    let (ssid, password) = WIFI_CONFIG.split_once(':').unwrap_or((WIFI_CONFIG, ""));
    info!("Connecting to WiFi network {ssid:?}");
    let mut wifi = BlockingWifi::wrap(
        EspWifi::new(modem, sys_loop.clone(), Some(nvs)).expect("Failed to create WiFi driver"),
        sys_loop,
    )
    .expect("Failed to create WiFi driver");
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into().expect("SSID too long"),
        password: password.try_into().expect("Password too long"),
        // The default, WPA2, won't join an open network.
        auth_method: match (WIFI_EAP_IDENTITY, password.is_empty()) {
            (Some(_), _) => AuthMethod::WPA2Enterprise,
            (None, true) => AuthMethod::None,
            (None, false) => AuthMethod::WPA2Personal,
        },
        ..Default::default()
    }))
    .expect("Failed to configure WiFi");
    if let Some(identity) = WIFI_EAP_IDENTITY {
        configure_eap(identity, password);
    }
    wifi.start().expect("Failed to start WiFi");
    wifi.connect().expect("Failed to connect to WiFi");
    wifi.wait_netif_up().expect("Failed to get an IP address");
    let ip = wifi
        .wifi()
        .sta_netif()
        .get_ip_info()
        .expect("No IP info")
        .ip;
    info!("WiFi connected, IP {ip}");

    Wifi {
        _wifi: wifi,
        _sntp: sync_clock(),
        ip: Ipv4Addr::from(ip.octets()),
    }
}

/// Sets up EAP-TTLS with PAP, checking the server against ISRG Root X1 and `WIFI_EAP_DOMAIN`.
fn configure_eap(identity: &str, password: &str) {
    info!("Using WPA2-Enterprise as {identity:?}");
    let domain = WIFI_EAP_DOMAIN.map(|d| CString::new(d).expect("NUL in WIFI_EAP_DOMAIN"));
    unsafe {
        esp!(esp_eap_client_set_identity(
            identity.as_ptr(),
            identity.len() as i32
        ))
        .expect("Failed to set EAP identity");
        esp!(esp_eap_client_set_username(
            identity.as_ptr(),
            identity.len() as i32
        ))
        .expect("Failed to set EAP username");
        esp!(esp_eap_client_set_password(
            password.as_ptr(),
            password.len() as i32
        ))
        .expect("Failed to set EAP password");
        esp!(esp_eap_client_set_ttls_phase2_method(
            esp_eap_ttls_phase2_types_ESP_EAP_TTLS_PHASE2_PAP
        ))
        .expect("Failed to set EAP phase 2 method");
        esp!(esp_eap_client_set_ca_cert(
            EAP_CA_CERT.as_ptr(),
            EAP_CA_CERT.len() as i32
        ))
        .expect("Failed to set EAP CA certificate");
        if let Some(domain) = &domain {
            esp!(esp_eap_client_set_domain_name(domain.as_ptr()))
                .expect("Failed to set EAP server domain");
        }
        esp!(esp_wifi_sta_enterprise_enable()).expect("Failed to enable WPA2-Enterprise");
    }
}
