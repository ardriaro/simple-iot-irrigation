//! Isi layar OLED 128x64.

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::BinaryColor,
    prelude::*,
    text::{Baseline, Text},
};

use crate::logika::Status;

pub fn gambar<D>(layar: &mut D, status: &[Status; 5]) -> Result<(), D::Error>
where
    D: DrawTarget<Color = BinaryColor>,
{
    let gaya = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
    let mut tulis = |teks: &str, x: i32, y: i32| {
        Text::with_baseline(teks, Point::new(x, y), gaya, Baseline::Top)
            .draw(layar)
            .map(|_| ())
    };

    tulis("PINTU IRIGASI", 25, 0)?;
    const NAMA: [&str; 5] = ["Pintu 1", "Pintu 2", "Pintu 3", "Pintu 4", "Pintu 5"];
    for (i, (nama, s)) in NAMA.iter().zip(status).enumerate() {
        let y = 13 + 10 * i as i32;
        let teks = match s {
            Status::Tertutup => "TERTUTUP",
            Status::Terbuka => "TERBUKA",
            Status::Membuka => "MEMBUKA..",
            Status::Menutup => "MENUTUP..",
        };
        tulis(nama, 4, y)?;
        tulis(teks, 62, y)?;
    }
    Ok(())
}
