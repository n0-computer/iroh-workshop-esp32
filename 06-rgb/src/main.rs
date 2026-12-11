//! Step 6: an RGB LED that follows the clock.
//!
//! Red at night, white during the day, with slow fades between them, on
//! Romanian time. The clock comes from SNTP once WiFi is up, and keeps running
//! when WiFi goes away. The device also offers the RGB protocol
//! (`../protocol/src/rgb.rs`): a color set remotely shows for [`OVERRIDE`],
//! then the schedule takes over again.
//!
//! Wiring, on the XIAO ESP32-C5, for a common-anode LED:
//!
//! | XIAO pin | GPIO   | Connect to                                     |
//! |----------|--------|------------------------------------------------|
//! | 3V3      |        | the LED's common (longest) leg                 |
//! | D8       | GPIO8  | resistor, then the LED's red leg               |
//! | D9       | GPIO9  | resistor, then the LED's green leg             |
//! | D10      | GPIO10 | resistor, then the LED's blue leg              |
//!
//! For a common-cathode LED, the common leg goes to GND instead; clear
//! [`COMMON_ANODE`].

use std::time::{Duration, Instant};

use esp_idf_svc::hal::gpio::PinDriver;
use esp_idf_svc::hal::ledc::{config::TimerConfig, LedcDriver, LedcTimerDriver};
use esp_idf_svc::hal::units::Hertz;
use esp_idf_svc::sys;
use iroh::protocol::Router;
use irpc::iroh::IrohProtocol;
use light_protocol::rgb::{Color, RgbMessage, RgbProtocol, ALPN};
use log::info;

/// Is the LED's common leg on 3V3 (common anode) rather than GND (common
/// cathode)? Then a color lights when its pin is low, so the duty is inverted.
const COMMON_ANODE: bool = true;

/// Romania: EET (UTC+2), and EEST (UTC+3) from the last Sunday in March, 03:00,
/// to the last Sunday in October, 04:00. POSIX TZ format.
const TIME_ZONE: &str = "EET-2EEST,M3.5.0/3,M10.5.0/4";

/// How long a remotely set color shows before the schedule takes over again.
const OVERRIDE: Duration = Duration::from_secs(10);

const RED: Color = Color { r: 255, g: 0, b: 0 };
const WHITE: Color = Color { r: 255, g: 255, b: 255 };

const HOUR: u32 = 3600;
const MINUTE: u32 = 60;

/// The color for a local time of day, in seconds since midnight.
///
/// - 21:00 to 07:00: red
/// - 07:00 to 07:15: red fades to white
/// - 07:15 to 20:00: white
/// - 20:00 to 21:00: white fades to red
fn scheduled_color(seconds: u32) -> Color {
    const MORNING: u32 = 7 * HOUR;
    const MORNING_FADE: u32 = 15 * MINUTE;
    const EVENING: u32 = 20 * HOUR;
    const EVENING_FADE: u32 = HOUR;
    if seconds < MORNING {
        RED
    } else if seconds < MORNING + MORNING_FADE {
        mix(RED, WHITE, (seconds - MORNING) as f32 / MORNING_FADE as f32)
    } else if seconds < EVENING {
        WHITE
    } else if seconds < EVENING + EVENING_FADE {
        mix(WHITE, RED, (seconds - EVENING) as f32 / EVENING_FADE as f32)
    } else {
        RED
    }
}

/// From `a` (at 0) to `b` (at 1).
fn mix(a: Color, b: Color, t: f32) -> Color {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Color { r: channel(a.r, b.r), g: channel(a.g, b.g), b: channel(a.b, b.b) }
}

/// The local time of day, in seconds since midnight, in [`TIME_ZONE`].
fn local_time_of_day() -> u32 {
    let now = unsafe { sys::time(std::ptr::null_mut()) };
    let mut tm: sys::tm = unsafe { std::mem::zeroed() };
    unsafe { sys::localtime_r(&now, &mut tm) };
    tm.tm_hour as u32 * HOUR + tm.tm_min as u32 * MINUTE + tm.tm_sec as u32
}

/// One PWM channel per color.
struct Rgb<'d> {
    r: LedcDriver<'d>,
    g: LedcDriver<'d>,
    b: LedcDriver<'d>,
}

impl Rgb<'_> {
    fn set(&mut self, color: Color) {
        for (channel, value) in [(&mut self.r, color.r), (&mut self.g, color.g), (&mut self.b, color.b)] {
            let max = channel.get_max_duty();
            let duty = max * value as u32 / 255;
            let duty = if COMMON_ANODE { max - duty } else { duty };
            channel.set_duty(duty).ok();
        }
    }
}

#[esp32::main]
async fn main() {
    let board = esp32::init();

    // The yellow user LED (GPIO27, active low) stays on: a sign the board runs.
    let mut power_led = PinDriver::output(board.pins.gpio27).expect("Failed to set up the user LED");
    power_led.set_low().expect("Failed to switch the user LED on");

    // 5 kHz is far too fast to see flicker. All three channels share the timer.
    let timer = LedcTimerDriver::new(board.ledc.timer0, &TimerConfig::default().frequency(Hertz(5_000)))
        .expect("Failed to set up the PWM timer");
    let mut led = Rgb {
        r: LedcDriver::new(board.ledc.channel0, &timer, board.pins.gpio8).expect("Failed to set up red"),
        g: LedcDriver::new(board.ledc.channel1, &timer, board.pins.gpio9).expect("Failed to set up green"),
        b: LedcDriver::new(board.ledc.channel2, &timer, board.pins.gpio10).expect("Failed to set up blue"),
    };

    // Red, green, blue once at startup, to check the wiring.
    for color in [RED, Color { r: 0, g: 255, b: 0 }, Color { r: 0, g: 0, b: 255 }] {
        led.set(color);
        std::thread::sleep(Duration::from_millis(400));
    }
    led.set(Color::default());

    std::env::set_var("TZ", TIME_ZONE);
    unsafe { sys::tzset() };

    // Waits for the clock: until SNTP has set it, we don't know what to show.
    let mut wifi = esp32::connect_wifi(board.modem, board.sys_loop, board.nvs.clone());
    let now = local_time_of_day();
    info!("Local time {:02}:{:02}:{:02}", now / HOUR, now / MINUTE % 60, now % 60);
    let mut color = scheduled_color(now);
    led.set(color);

    let secret_key = esp32::load_or_create_secret_key(board.nvs);
    let endpoint = iroh::Endpoint::builder(esp32::N0)
        .secret_key(secret_key)
        .bind()
        .await
        .expect("Failed to bind the endpoint");
    info!("RGB clock ready, endpoint id {}", endpoint.id());

    let (sender, mut requests) = tokio::sync::mpsc::channel(4);
    let _router = Router::builder(endpoint)
        .accept(ALPN, IrohProtocol::<RgbProtocol>::new(irpc::LocalSender::from(sender)))
        .spawn();

    // A remotely set color shows until then.
    let mut override_until: Option<Instant> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut ticks: u32 = 0;
    loop {
        tokio::select! {
            _ = tick.tick() => {
                if override_until.is_some_and(|until| Instant::now() >= until) {
                    info!("Back to the schedule");
                    override_until = None;
                }
                if override_until.is_none() {
                    let scheduled = scheduled_color(local_time_of_day());
                    if scheduled != color {
                        color = scheduled;
                        led.set(color);
                    }
                }
                ticks = ticks.wrapping_add(1);
                if ticks % 10 == 0 {
                    wifi.keep_connected();
                }
            }
            request = requests.recv() => {
                let Some(request) = request else { break };
                match request {
                    RgbMessage::Set(request) => {
                        color = request.inner;
                        info!("Color #{:02x}{:02x}{:02x} for {OVERRIDE:?}", color.r, color.g, color.b);
                        led.set(color);
                        override_until = Some(Instant::now() + OVERRIDE);
                        request.tx.send(color).await.ok();
                    }
                    RgbMessage::Get(request) => {
                        request.tx.send(color).await.ok();
                    }
                }
            }
        }
    }
}
