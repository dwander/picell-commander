//! 볼륨 — 드라이브 하나의 종류·이름·용량. 순수 값(규칙 7) — OS 에서 읽는 일은 [`crate::platform::volumes`].

use std::path::PathBuf;

/// 볼륨 종류 — 아이콘과 꺼내기 단추를 정한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    /// 내장 디스크(SATA·NVMe·가상 디스크).
    Internal,
    /// USB 로 붙은 장치.
    Usb,
    /// SD·MMC 카드.
    Sd,
    /// USB·SD 가 아닌 외장 볼륨(Thunderbolt SSD·디스크 이미지 — macOS 만 가른다).
    #[cfg_attr(all(not(target_os = "macos"), not(test)), expect(dead_code, reason = "분류는 macOS(DiskArbitration)만 만든다"))]
    External,
    /// 네트워크 드라이브 — 서버에 묻지 않으므로 용량이 없다.
    Network,
    /// 클라우드 앱이 드라이브 문자로 붙인 가상 볼륨(네이버 MYBOX·Google Drive) — 사이드바는 클라우드 묶음에 둔다([`super::scan`]).
    Cloud,
    /// CD·DVD·Blu-ray.
    Optical,
    /// 가르지 못했다 — 내장처럼 다룬다(꺼내기 단추 없음).
    Unknown,
}

impl VolumeKind {
    /// 안전 제거(꺼내기)가 필요한 외부 장치인가 — 꺼내기 단추의 유일한 기준.
    pub fn is_ejectable(self) -> bool {
        matches!(self, Self::Usb | Self::Sd | Self::External)
    }

    /// 볼륨 이름(라벨)이 없을 때 쓰는 종류 이름.
    #[cfg_attr(not(target_os = "windows"), expect(dead_code, reason = "이름 없는 볼륨은 Windows 드라이브 문자에만 있다"))]
    pub fn label(self) -> &'static str {
        match self {
            Self::Internal => "로컬 디스크",
            Self::Usb => "USB 드라이브",
            Self::Sd => "SD 카드",
            Self::External => "외장 드라이브",
            Self::Network => "네트워크 드라이브",
            Self::Cloud => "클라우드 드라이브",
            Self::Optical => "CD 드라이브",
            Self::Unknown => "드라이브",
        }
    }
}

/// 드라이브 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    /// 보이는 이름 — Windows 는 탐색기처럼 `이름 (E:)`.
    pub name: String,
    /// 볼륨 맨 위(`E:\`, `/Volumes/SD_CARD`).
    pub root: PathBuf,
    pub kind: VolumeKind,
    /// 용량 — 서버에 묻지 않는 네트워크·클라우드, 매체 없는 광학 드라이브는 없다.
    pub space: Option<Space>,
}

/// 볼륨 용량(바이트).
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub total: u64,
    /// 이 사용자가 쓸 수 있는 빈 자리.
    pub free: u64,
}

/// 이만큼 찼으면 거의 찼다고 알린다(사용량 막대가 위험 색).
const NEARLY_FULL: f32 = 0.9;
/// 사용량 막대를 견주는 눈금 수 — 막대 폭이 100px 안팎이라 1% 면 1px 이다.
const METER_STEPS: f32 = 100.0;

impl Space {
    /// 쓴 비율(0‥1). 전체가 0 이면 0.
    pub fn used_fraction(self) -> f32 {
        if self.total == 0 {
            return 0.0;
        }
        (self.total.saturating_sub(self.free) as f64 / self.total as f64) as f32
    }

    pub fn is_nearly_full(self) -> bool {
        self.used_fraction() >= NEARLY_FULL
    }

    fn meter_step(self) -> u32 {
        (self.used_fraction() * METER_STEPS).round() as u32
    }
}

/// 화면에 보이는 만큼만 견준다(글자로 적은 크기와 사용량 막대 눈금). 빈 자리는 시스템 드라이브에서 수시로 바이트 단위로
/// 바뀌어, 그대로 견주면 드라이브 목록을 읽을 때마다([`super::POLL_INTERVAL`]) "바뀜" 이 되어 사이드바가 다시 그려진다.
impl PartialEq for Space {
    fn eq(&self, other: &Self) -> bool {
        format_size(self.free) == format_size(other.free)
            && format_size(self.total) == format_size(other.total)
            && self.meter_step() == other.meter_step()
    }
}

/// 크기 단위 한 칸 — 그 OS 의 파일 관리자를 따른다: 탐색기는 1024, Finder 는 1000.
const UNIT: u64 = cfg_select! { target_os = "macos" => 1000, _ => 1024 };
const UNIT_NAMES: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
/// 이보다 작은 값은 소수 한 자리까지 적는다(`9.4 GB`), 크면 정수로(`412 GB`).
const DECIMAL_BELOW: f64 = 10.0;

/// 바이트 수를 읽기 좋게 — `412 GB`, `9.4 GB`, `1.2 TB`.
pub fn format_size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= UNIT as f64 && unit < UNIT_NAMES.len() - 1 {
        value /= UNIT as f64;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    // 반올림한 뒤에 견준다 — 9.96 을 `10.0` 으로 적지 않게.
    let tenths = (value * 10.0).round() / 10.0;
    if tenths < DECIMAL_BELOW { format!("{tenths:.1} {}", UNIT_NAMES[unit]) } else { format!("{value:.0} {}", UNIT_NAMES[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = UNIT * UNIT * UNIT;

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(412 * GB), "412 GB");
        assert_eq!(format_size(GB * 94 / 10), "9.4 GB");
        assert_eq!(format_size(GB * 1996 / 200), "10 GB", "9.98 은 반올림해 정수로");
        assert_eq!(format_size(1200 * GB / 1000 * UNIT), "1.2 TB");
    }

    #[test]
    fn used_fraction_and_nearly_full() {
        let space = |free| Space { total: 100 * GB, free };
        assert_eq!(space(100 * GB).used_fraction(), 0.0);
        assert!(!space(50 * GB).is_nearly_full());
        assert!(space(5 * GB).is_nearly_full());
        assert_eq!(Space { total: 0, free: 0 }.used_fraction(), 0.0);
    }

    #[test]
    fn space_compares_only_what_is_shown() {
        let a = Space { total: 476 * GB, free: 120 * GB };
        // 몇 KB 바뀐 빈 자리는 같은 모습이다.
        assert_eq!(a, Space { free: 120 * GB - 4096, ..a });
        assert_ne!(a, Space { free: 100 * GB, ..a });
    }

    #[test]
    fn only_external_devices_eject() {
        assert!(VolumeKind::Usb.is_ejectable() && VolumeKind::Sd.is_ejectable() && VolumeKind::External.is_ejectable());
        for kind in [VolumeKind::Internal, VolumeKind::Network, VolumeKind::Cloud, VolumeKind::Optical, VolumeKind::Unknown] {
            assert!(!kind.is_ejectable(), "{kind:?}");
        }
    }
}
