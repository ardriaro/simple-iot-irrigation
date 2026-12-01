//! Uji performa Rust pada ESP32 (simulasi Wokwi atau board asli).
//! Letakkan di src/bin/bench.rs

#![no_std]
#![no_main]

use core::hint::black_box;
use esp_backtrace as _;
use esp_hal::{clock::CpuClock, delay::Delay, main, time::Instant};
use esp_println::println;
use simple_iot_irrigation::logika::{Pintu, Tombol, sudut_ke_duty};

esp_bootloader_esp_idf::esp_app_desc!();

/// Jumlah pengulangan tiap uji.
const ULANG: u32 = 100;

// --- beban uji ---

/// Pembangkit angka semu agar data uji sama di setiap bahasa.
fn xorshift(x: &mut u32) -> u32 {
    *x ^= *x << 13;
    *x ^= *x >> 17;
    *x ^= *x << 5;
    *x
}

/// CRC-32 (bit demi bit).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Filter FIR 16 tap dengan bilangan bulat.
fn fir(masukan: &[i32; 1024]) -> u32 {
    const KOEF: [i32; 16] = [1, 2, 4, 7, 11, 14, 16, 17, 17, 16, 14, 11, 7, 4, 2, 1];
    let mut jumlah = 0_u32;
    for jendela in masukan.windows(16) {
        let mut y = 0_i32;
        for (x, k) in jendela.iter().zip(&KOEF) {
            y += x * k;
        }
        jumlah = jumlah.wrapping_add(y as u32);
    }
    jumlah
}

/// Insertion sort 256 angka.
fn urutkan(mut data: [u32; 256]) -> u32 {
    for i in 1..data.len() {
        let nilai = data[i];
        let mut j = i;
        while j > 0 && data[j - 1] > nilai {
            data[j] = data[j - 1];
            j -= 1;
        }
        data[j] = nilai;
    }
    data.iter()
        .fold(0, |h: u32, &v| h.wrapping_mul(31).wrapping_add(v))
}

/// Logika irigasi: 1000 siklus untuk 5 tombol dan 5 pintu.
fn logika_irigasi() -> u32 {
    let mut tombol = [Tombol::new(); 5];
    let mut pintu = [Pintu::new(); 5];
    let mut jumlah = 0_u32;
    for siklus in 0..1000_u64 {
        let kini = siklus * 10;
        for i in 0..5 {
            // Tiap tombol ditekan bergantian dengan periode berbeda.
            let ditekan = black_box((siklus / (10 + i as u64)) % 2 == 1);
            if tombol[i].update(ditekan, kini) {
                pintu[i].balik();
            }
            jumlah = jumlah.wrapping_add(sudut_ke_duty(pintu[i].langkah()));
        }
    }
    jumlah
}

// --- akhir beban uji ---

/// Menjalankan satu uji dan mencetak hasil dalam format CSV.
fn ukur(nama: &str, mut uji: impl FnMut() -> u32) {
    let hasil = uji(); // pemanasan, tidak dihitung
    let (mut min, mut maks, mut total) = (u64::MAX, 0, 0);
    for _ in 0..ULANG {
        let mulai = Instant::now();
        let h = black_box(uji());
        let lama = mulai.elapsed().as_micros();
        assert_eq!(h, hasil, "hasil uji tidak konsisten");
        min = min.min(lama);
        maks = maks.max(lama);
        total += lama;
    }
    let ulang = u64::from(ULANG);
    println!(
        "{},{},{}.{:02},{},0x{:08X}",
        nama,
        min,
        total / ulang,
        total % ulang * 100 / ulang,
        maks,
        hasil
    );
}

#[main]
fn main() -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let _p = esp_hal::init(config);

    let mut benih = 0x1234_5678_u32;
    let mut byte = [0_u8; 1024];
    byte.iter_mut()
        .for_each(|b| *b = xorshift(&mut benih) as u8);
    let mut sinyal = [0_i32; 1024];
    sinyal
        .iter_mut()
        .for_each(|s| *s = (xorshift(&mut benih) % 4096) as i32);
    let mut acak = [0_u32; 256];
    acak.iter_mut().for_each(|a| *a = xorshift(&mut benih));

    println!("=== UJI RUST, ESP32 240 MHz, {} kali ===", ULANG);
    println!("uji,min_us,rata_us,maks_us,checksum");
    ukur("crc32_1024B", || crc32(black_box(&byte)));
    ukur("fir16_1024", || fir(black_box(&sinyal)));
    ukur("sort_256", || urutkan(black_box(acak)));
    ukur("logika_irigasi", logika_irigasi);
    println!("=== SELESAI ===");

    let delay = Delay::new();
    loop {
        delay.delay_millis(1_000);
    }
}
