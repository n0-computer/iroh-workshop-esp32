//! Each press of the BOOT button drives D1 high for a fixed time.
//!
//! The pulse is always `PULSE_MS` long, however long the button is held; the
//! next pulse needs the button released and pressed again.
//!
//! No WiFi, no iroh, just the pins. On the XIAO ESP32-C5, D1 is GPIO0 and the
//! BOOT button is GPIO28 (reads low while pressed).

use esp_idf_svc::hal::{
    delay::{Ets, FreeRtos},
    gpio::{PinDriver, Pull},
    peripherals::Peripherals,
};
use log::info;

/// How long D1 stays high after a press, in milliseconds.
const PULSE_MS: u32 = 15;

fn main() {
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    let pins = Peripherals::take().expect("Failed to take peripherals").pins;
    let mut d1 = PinDriver::output(pins.gpio0).expect("Failed to set up D1");
    d1.set_low().ok();
    let button = PinDriver::input(pins.gpio28, Pull::Up).expect("Failed to set up the button");
    info!("Ready: press BOOT for a {PULSE_MS} ms pulse on D1");

    // Checking every 10 ms also debounces the button.
    let mut was_pressed = false;
    loop {
        let pressed = button.is_low();
        if pressed && !was_pressed {
            info!("BOOT pressed, D1 high for {PULSE_MS} ms");
            d1.set_high().ok();
            // Busy-wait: exact to the microsecond, where FreeRTOS ticks are 10 ms.
            Ets::delay_ms(PULSE_MS);
            d1.set_low().ok();
        }
        was_pressed = pressed;
        FreeRtos::delay_ms(10);
    }
}
