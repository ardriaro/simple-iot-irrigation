//! Logika tombol dan gerak pintu. Tidak bergantung pada hardware.

/// Sudut servo saat pintu tertutup dan terbuka. Sesuaikan dengan mekanik maket.
pub const SUDUT_TUTUP: u16 = 0;
pub const SUDUT_BUKA: u16 = 90;
/// Perubahan sudut tiap langkah (20 ms): 90 derajat ditempuh sekitar 0,9 detik.
const LANGKAH: u16 = 2;
/// Lama tombol harus stabil agar diterima.
const DEBOUNCE_MS: u64 = 40;

/// Lebar pulsa servo untuk 0 dan 180 derajat, dalam mikrodetik.
const PULSA_MIN_US: u32 = 500;
const PULSA_MAKS_US: u32 = 2_400;
/// Periode PWM 50 Hz.
const PERIODE_US: u32 = 20_000;
/// Resolusi timer PWM 14 bit.
const DUTY_PENUH: u32 = 1 << 14;

/// Mengubah sudut (0-180) menjadi nilai duty PWM.
pub fn sudut_ke_duty(sudut: u16) -> u32 {
    let sudut = u32::from(sudut.min(180));
    let pulsa = PULSA_MIN_US + (PULSA_MAKS_US - PULSA_MIN_US) * sudut / 180;
    pulsa * DUTY_PENUH / PERIODE_US
}

/// Melaporkan `true` satu kali setiap tombol ditekan.
#[derive(Clone, Copy)]
pub struct Tombol {
    stabil: bool,
    calon: bool,
    sejak: u64,
}

impl Tombol {
    pub const fn new() -> Self {
        Self {
            stabil: false,
            calon: false,
            sejak: 0,
        }
    }

    pub fn update(&mut self, ditekan: bool, kini: u64) -> bool {
        if ditekan != self.calon {
            self.calon = ditekan;
            self.sejak = kini;
        } else if ditekan != self.stabil && kini - self.sejak >= DEBOUNCE_MS {
            self.stabil = ditekan;
            return ditekan;
        }
        false
    }
}

impl Default for Tombol {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Tertutup,
    Terbuka,
    Membuka,
    Menutup,
}

#[derive(Clone, Copy)]
pub struct Pintu {
    sudut: u16,
    buka: bool,
}

impl Pintu {
    /// Semua pintu tertutup saat alat dinyalakan.
    pub const fn new() -> Self {
        Self {
            sudut: SUDUT_TUTUP,
            buka: false,
        }
    }

    /// Membalik perintah: buka menjadi tutup, dan sebaliknya.
    pub fn balik(&mut self) {
        self.buka = !self.buka;
    }

    /// Maju satu langkah menuju target, lalu mengembalikan sudut sekarang.
    pub fn langkah(&mut self) -> u16 {
        if self.buka {
            self.sudut = (self.sudut + LANGKAH).min(SUDUT_BUKA);
        } else {
            self.sudut = self.sudut.saturating_sub(LANGKAH).max(SUDUT_TUTUP);
        }
        self.sudut
    }

    pub fn status(&self) -> Status {
        match self.buka {
            true if self.sudut == SUDUT_BUKA => Status::Terbuka,
            true => Status::Membuka,
            false if self.sudut == SUDUT_TUTUP => Status::Tertutup,
            false => Status::Menutup,
        }
    }
}

impl Default for Pintu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn duty_servo() {
        assert_eq!(sudut_ke_duty(0), 409);
        assert_eq!(sudut_ke_duty(90), 1187);
        assert_eq!(sudut_ke_duty(180), 1966);
        assert_eq!(sudut_ke_duty(999), 1966);
    }

    #[test]
    fn satu_tekan_satu_kejadian() {
        let mut t = Tombol::new();
        assert!(!t.update(true, 0));
        assert!(t.update(true, 40));
        assert!(!t.update(true, 5_000)); // ditahan: tidak berulang
        assert!(!t.update(false, 5_010));
        assert!(!t.update(false, 5_050)); // dilepas
        assert!(!t.update(true, 5_100));
        assert!(t.update(true, 5_140));
    }

    #[test]
    fn pantulan_diabaikan() {
        let mut t = Tombol::new();
        for i in 0..20 {
            assert!(!t.update(i % 2 == 0, i * 10));
        }
    }

    #[test]
    fn buka_lalu_tutup() {
        let mut p = Pintu::new();
        assert_eq!(p.status(), Status::Tertutup);
        p.balik();
        assert_eq!(p.status(), Status::Membuka);
        for _ in 0..45 {
            p.langkah();
        }
        assert_eq!(p.status(), Status::Terbuka);
        assert_eq!(p.langkah(), SUDUT_BUKA);
        p.balik();
        assert_eq!(p.status(), Status::Menutup);
        for _ in 0..45 {
            p.langkah();
        }
        assert_eq!(p.status(), Status::Tertutup);
    }

    #[test]
    fn bisa_balik_di_tengah_jalan() {
        let mut p = Pintu::new();
        p.balik();
        p.langkah();
        p.balik();
        assert_eq!(p.status(), Status::Menutup);
        assert_eq!(p.langkah(), SUDUT_TUTUP);
        assert_eq!(p.status(), Status::Tertutup);
    }
}
