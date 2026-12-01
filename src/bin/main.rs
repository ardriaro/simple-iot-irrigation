#![no_std]
#![no_main]
#![deny(clippy::mem_forget)]

use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};
use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{DriveMode, Input, InputConfig, Pull},
    i2c::master::{Config as I2cConfig, I2c},
    ledc::{
        LSGlobalClkSource, Ledc, LowSpeed,
        channel::{self, ChannelHW, ChannelIFace},
        timer::{self, TimerIFace},
    },
    main,
    rtc_cntl::{Rtc, RwdtStage},
    time::{Duration, Instant, Rate},
};
use simple_iot_irrigation::{
    logika::{Pintu, Status, Tombol, sudut_ke_duty},
    tampilan,
};
use log::{info, warn};
use ssd1306::{I2CDisplayInterface, Ssd1306, prelude::*};

esp_bootloader_esp_idf::esp_app_desc!();

#[main]
fn main() -> ! {
    esp_println::logger::init_logger(log::LevelFilter::Info);

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let p = esp_hal::init(config);

    // Tombol 1-5: GPIO13, 14, 16, 17, 18 (tersambung ke GND saat ditekan).
    let pullup = InputConfig::default().with_pull(Pull::Up);
    let input = [
        Input::new(p.GPIO13, pullup),
        Input::new(p.GPIO14, pullup),
        Input::new(p.GPIO16, pullup),
        Input::new(p.GPIO17, pullup),
        Input::new(p.GPIO18, pullup),
    ];

    // PWM 50 Hz untuk servo.
    let mut ledc = Ledc::new(p.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);
    let mut pwm_timer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    pwm_timer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty14Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_hz(50),
        })
        .expect("konfigurasi timer PWM gagal");

    // Servo 1-5: GPIO19, 21, 22, 23, 25.
    let mut servo = [
        ledc.channel(channel::Number::Channel0, p.GPIO19),
        ledc.channel(channel::Number::Channel1, p.GPIO21),
        ledc.channel(channel::Number::Channel2, p.GPIO22),
        ledc.channel(channel::Number::Channel3, p.GPIO23),
        ledc.channel(channel::Number::Channel4, p.GPIO25),
    ];
    let mut pintu = [Pintu::new(); 5];
    for (s, pt) in servo.iter_mut().zip(&mut pintu) {
        s.configure(channel::config::Config {
            timer: &pwm_timer,
            duty_pct: 0,
            drive_mode: DriveMode::PushPull,
        })
        .expect("konfigurasi servo gagal");
        s.set_duty_hw(sudut_ke_duty(pt.langkah()));
    }

    // OLED: SDA GPIO26, SCL GPIO27.
    let i2c = I2c::new(
        p.I2C0,
        I2cConfig::default().with_frequency(Rate::from_khz(400)),
    )
    .expect("konfigurasi I2C gagal")
    .with_sda(p.GPIO26)
    .with_scl(p.GPIO27);
    let mut oled = Ssd1306::new(
        I2CDisplayInterface::new(i2c),
        DisplaySize128x64,
        DisplayRotation::Rotate0,
    )
    .into_buffered_graphics_mode();
    // Pintu tetap bisa dikendalikan walaupun layar bermasalah.
    if oled.init().is_err() {
        warn!("OLED tidak terdeteksi, periksa wiring");
    }

    // Watchdog: ESP32 di-reset jika program macet lebih dari 2 detik.
    let mut rtc = Rtc::new(p.RTC_TIMER);
    rtc.rwdt
        .set_timeout(RwdtStage::Stage0, Duration::from_secs(2));
    rtc.rwdt.enable();

    let delay = Delay::new();
    let mut tombol = [Tombol::new(); 5];
    let mut tampil: Option<[Status; 5]> = None;
    let mut servo_terakhir = Instant::now();

    info!("Sistem pintu irigasi siap");

    loop {
        let kini = Instant::now().duration_since_epoch().as_millis();

        for i in 0..5 {
            if tombol[i].update(input[i].is_low(), kini) {
                pintu[i].balik();
                info!("Pintu {}: {:?}", i + 1, pintu[i].status());
            }
        }

        if servo_terakhir.elapsed() >= Duration::from_millis(20) {
            servo_terakhir = Instant::now();
            for (s, pt) in servo.iter_mut().zip(&mut pintu) {
                s.set_duty_hw(sudut_ke_duty(pt.langkah()));
            }
        }

        // Layar hanya digambar ulang saat ada perubahan status.
        let status = pintu.map(|pt| pt.status());
        if tampil != Some(status) {
            let _ = oled.clear(BinaryColor::Off);
            let _ = tampilan::gambar(&mut oled, &status);
            let _ = oled.flush();
            tampil = Some(status);
        }

        rtc.rwdt.feed();
        delay.delay_millis(5);
    }
}
