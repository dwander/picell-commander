//! [`super`] 의 macOS 구현 — picell-gpui `services/mac_fs.rs`·`folder.rs`(클라우드)·`eject.rs` 를 옮겼다.
//!
//! # 볼륨
//! 부팅 디스크(`/`)와 `/Volumes` 아래 마운트된 볼륨들(Finder 사이드바의 "위치"). 부팅 디스크의 이름("Macintosh HD")은
//! `/Volumes` 안에 `/` 를 가리키는 링크로 있어, 훑다가 `/` 로 풀리는 항목을 만나면 그 이름을 쓴다. 복구·시스템 볼륨은
//! `nobrowse` 로 마운트돼 Finder 처럼 숨긴다.
//!
//! # 종류
//! DiskArbitration 설명 사전의 네트워크 여부·장치 프로토콜(USB / Secure Digital …)·매체 종류. 네트워크 볼륨은 마운트 표만
//! 본다 — canonicalize·is_dir·statfs 는 서버까지 가서, 응답 없는 서버 하나가 목록 전체를 막는다(picell-gpui 실측).
//!
//! # 남은 자리
//! Finder 의 "사용 가능" 과 같은 값(`volumeAvailableCapacityForImportantUsage` — 지울 수 있는 캐시 등 purgeable 공간까지 친다).
//! `statfs` 의 빈 블록만 세면 Finder 보다 훨씬 적게 나온다(맥 실측: 60 GB ↔ Finder 78 GB). 탐색기 값을 쓰는 Windows 와 같은 원칙 —
//! 그 OS 의 파일 관리자와 같은 수를 보인다.

use crate::places::{EjectError, Place, PlaceKind, Space, Volume, VolumeKind};
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use core_foundation::url::{CFURL, CFURLRef};
use std::ffi::{CStr, CString, OsStr};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

/// 마운트된 볼륨이 놓이는 곳 — Finder 가 외장·네트워크 볼륨을 붙이는 표준 위치.
const VOLUMES_DIR: &str = "/Volumes";
/// 부팅 디스크의 맨 위.
const BOOT_ROOT: &str = "/";
/// 부팅 디스크 이름을 못 얻었을 때.
const BOOT_FALLBACK_NAME: &str = "Macintosh HD";
/// 서버에 붙는 파일 시스템 — 이 볼륨은 마운트 표만으로 채운다.
const NETWORK_FS_TYPES: [&str; 5] = [SMB_FS_TYPE, "nfs", "afpfs", "webdav", "ftp"];
const SMB_FS_TYPE: &str = "smbfs";
/// iCloud Drive — File Provider 밖에 따로 산다(Finder 도 사이드바에서 따로 다룬다).
const ICLOUD_DRIVE: &str = "Library/Mobile Documents/com~apple~CloudDocs";
/// File Provider 클라우드가 모이는 곳(macOS 12.3+) — Dropbox·Google Drive·OneDrive·MYBOX 가 `<제공자>-<계정>` 폴더로 온다.
const CLOUD_STORAGE: &str = "Library/CloudStorage";

pub fn volumes() -> Vec<Volume> {
    let mounts = mount_table();
    let (boot_name, entries) = scan_volumes(&mounts);
    // 볼륨 설명은 세션 하나로 묻는다.
    let session = DaSession::new();
    let mut others: Vec<Volume> = entries
        .into_iter()
        .map(|entry| match entry.network_source {
            // 서버에 붙는 파일 시스템 — 마운트 표의 출처에서 공유 이름을 읽는다(서버에 묻지 않는다). 마운트 폴더 이름은 붙는
            // 방식에 따라 서버 주소(`192.168.0.4`)로 잡혀 사용자가 고른 공유가 안 보인다.
            Some(source) => Volume {
                name: smb_share(&source).unwrap_or(entry.name),
                root: entry.path,
                kind: VolumeKind::Network,
                space: None,
            },
            None => {
                let kind = kind_of(session.as_ref(), &entry.probe);
                let space = (kind != VolumeKind::Network).then(|| space(&entry.path)).flatten();
                Volume { name: entry.name, root: entry.path, kind, space }
            }
        })
        .collect();
    // 마운트 순서(비결정적)에 목록이 흔들리지 않게 이름 차례로.
    others.sort_by_key(|volume| volume.name.to_lowercase());
    let boot = Volume {
        name: boot_name.unwrap_or_else(|| BOOT_FALLBACK_NAME.to_string()),
        root: PathBuf::from(BOOT_ROOT),
        kind: VolumeKind::Internal,
        space: space(Path::new(BOOT_ROOT)),
    };
    std::iter::once(boot).chain(others).collect()
}

/// iCloud Drive(맨 앞 — OS 기본 클라우드) + File Provider 클라우드(이름 차례).
///
/// ⚠ 클라우드 폴더는 전부 숨김 플래그가 붙은 `~/Library` 아래라, 폴더를 따라 내려가서는 닿을 수 없다 — 이 목록이 유일한
/// 진입로다. 여기 파일은 대개 로컬에 없다(dataless) — 목록·이름은 메타데이터라 공짜지만 파일을 여는 순간 내려받는다.
pub fn cloud_folders() -> Vec<Place> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    let mut places = Vec::new();
    let icloud = home.join(ICLOUD_DRIVE);
    if icloud.is_dir() {
        places.push(Place::new("iCloud Drive", icloud, PlaceKind::Cloud));
    }
    places.extend(file_provider_folders(&home.join(CLOUD_STORAGE)));
    places
}

pub fn linux_roots() -> Vec<Place> {
    Vec::new()
}

/// `diskutil eject` — 마운트 해제·장치 꺼내기·사용 중 판단을 한 번에 하고 종료 코드로 답한다. DiskArbitration 의 `DADiskEject` 는
/// 비동기 콜백이라 결과를 받으려면 런루프를 돌려야 하는데, 이 함수는 백그라운드에서 동기로 불린다.
pub fn eject(root: &Path) -> Result<(), EjectError> {
    let output = std::process::Command::new("diskutil")
        .arg("eject")
        .arg(root)
        .output()
        .map_err(|error| EjectError::hard(format!("diskutil 을 실행하지 못했습니다 ({error})")))?;
    if output.status.success() {
        return Ok(());
    }
    // diskutil 은 실패 사유를 stderr 가 아니라 stdout 에 쓰는 일이 많다. 사유를 가르지 않고 모두 다시 해 볼 실패로 둔다 — 여기서
    // 실패하는 대부분이 "아직 사용 중" 이고, 아니어도 몇 초 더 해 보는 손해뿐이다.
    let output = [&output.stderr[..], &output.stdout[..]].map(String::from_utf8_lossy).join("\n");
    let reason = eject_reason(&output).unwrap_or_else(|| "알 수 없는 이유로 추출하지 못했습니다".to_string());
    Err(EjectError::busy(reason))
}

/// diskutil 실패 사유를 알림에 실을 만큼 짧게 — 막은 프로그램이 있으면 그 이름만(`사용 중인 프로그램: tail (PID 47946)`), 없으면
/// 첫 줄. 원문은 영어 여러 줄이라(맥 실측: "Unmount of disk13 failed: … / Unmount was dissented by PID 47946 (/usr/bin/tail) /
/// Dissenter parent PPID 1 (/sbin/launchd)") 알림이 길어진다.
fn eject_reason(output: &str) -> Option<String> {
    let blockers: Vec<String> = output.lines().filter_map(dissenter).collect();
    if !blockers.is_empty() {
        return Some(format!("사용 중인 프로그램: {}", blockers.join(", ")));
    }
    output.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string)
}

/// `… dissented by PID 47946 (/usr/bin/tail)` → `tail (PID 47946)`.
fn dissenter(line: &str) -> Option<String> {
    let (_, rest) = line.split_once("dissented by PID ")?;
    let (pid, program) = rest.split_once(' ')?;
    let program = program.trim().strip_circumfix('(', ')')?;
    let name = program.rsplit('/').next().unwrap_or(program);
    Some(format!("{name} (PID {pid})"))
}

/// `~/Library/CloudStorage/<제공자>-<계정>` 폴더들. 표시 이름은 계정을 뗀 제공자(`MYBOX-dwander` → "MYBOX") — 같은 제공자에
/// 계정이 여럿이면 둘 다 "MYBOX" 가 되어 못 가르므로 그때만 폴더 이름 그대로.
fn file_provider_folders(dir: &Path) -> Vec<Place> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let folders: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    let provider_of = |full: &str| full.split('-').next().unwrap_or(full).to_string();
    let mut places: Vec<Place> = folders
        .iter()
        .map(|(full, path)| {
            let provider = provider_of(full);
            let alone = folders.iter().filter(|(other, _)| provider_of(other) == provider).count() == 1;
            Place::new(if alone { provider } else { full.clone() }, path.clone(), PlaceKind::Cloud)
        })
        .collect();
    places.sort_by_key(|place| place.name.to_lowercase());
    places
}

/// `/Volumes` 의 한 칸 — 이름·종류를 묻기 전, 마운트 표와 경로만으로 아는 것.
struct VolumeEntry {
    /// 마운트 폴더 이름.
    name: String,
    /// 목록에 올릴 경로 — 로컬은 별칭을 푼 실제 경로, 네트워크는 마운트 자리 그대로.
    path: PathBuf,
    /// DiskArbitration 에 물을 자리(`/Volumes/<이름>`).
    probe: PathBuf,
    /// 서버에 붙는 파일 시스템이면 마운트 표의 출처(`//사용자@서버/공유`).
    network_source: Option<String>,
}

/// `/Volumes` 를 훑어 부팅 디스크의 이름과 보여 줄 볼륨들을 가른다.
fn scan_volumes(mounts: &[Mount]) -> (Option<String>, Vec<VolumeEntry>) {
    let mut boot_name = None;
    let mut entries = Vec::new();
    let Ok(dir) = std::fs::read_dir(VOLUMES_DIR) else {
        return (boot_name, entries);
    };
    for entry in dir.flatten() {
        let probe = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(mount) = mounts.iter().find(|mount| mount.dir == probe && NETWORK_FS_TYPES.contains(&mount.fs_type.as_str())) {
            if mount.browsable {
                entries.push(VolumeEntry { name, path: probe.clone(), probe, network_source: Some(mount.source.clone()) });
            }
            continue;
        }
        match std::fs::canonicalize(&probe) {
            // `/Volumes/<이름>` 이 `/` 로 풀리면 부팅 디스크의 별칭이다 — 목록에 또 넣지 않고 이름만 가져온다.
            Ok(real) if real == Path::new(BOOT_ROOT) => boot_name = Some(name),
            Ok(real) if real.is_dir() && is_browsable(&real) => {
                entries.push(VolumeEntry { name, path: real, probe, network_source: None });
            }
            // 마운트가 사라지는 중이거나 읽을 수 없는 항목.
            _ => {}
        }
    }
    (boot_name, entries)
}

/// 마운트 표의 SMB 출처(`//사용자@서버/공유`)에서 공유 이름 — 공백·한글이 `%20`·`%EC…` 로 온다. SMB 가 아니면 `None`.
fn smb_share(source: &str) -> Option<String> {
    let (_, path) = source.strip_prefix("//")?.split_once('/')?;
    let share = path.split('/').next().filter(|share| !share.is_empty())?;
    Some(percent_encoding::percent_decode_str(share).decode_utf8_lossy().into_owned())
}

/// Finder 가 보여 주는 볼륨인가 — 마운트 플래그에 `MNT_DONTBROWSE`(`nobrowse`)가 없으면. 판정 실패는 보여 주는 쪽.
///
/// ⚠ 마운트 표의 경로 접두로 대신하지 않는다 — `/Volumes` 안의 마운트되지 않은 빈 폴더(가상 머신이 남긴 것)는 경로로는 `/`
/// 아래지만 `statfs` 는 firmlink 를 따라 Data 볼륨(nobrowse)을 보고 숨긴다(picell-gpui 맥 실측).
fn is_browsable(mount: &Path) -> bool {
    statfs(mount).is_none_or(|sfs| sfs.f_flags & libc::MNT_DONTBROWSE as u32 == 0)
}

/// `statfs(2)` — 경로를 품은 파일 시스템. ⚠ 경로를 따라 들어가므로 네트워크 볼륨에는 쓰지 않는다.
fn statfs(path: &Path) -> Option<libc::statfs> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut sfs = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: NUL 로 끝나는 경로와 지역 출력 버퍼.
    if unsafe { libc::statfs(path.as_ptr(), sfs.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: 0 을 돌려주면 구조체 전체를 채운 것이다.
    Some(unsafe { sfs.assume_init() })
}

/// 볼륨 용량 — `statfs(2)`(블록 수가 64비트다 — `statvfs` 는 macOS 에서 32비트라 큰 볼륨에서 넘친다).
/// ⚠ 네트워크 볼륨에는 쓰지 않는다(서버까지 간다).
fn space(path: &Path) -> Option<Space> {
    let sfs = statfs(path)?;
    let block = u64::from(sfs.f_bsize);
    let total = sfs.f_blocks * block;
    // Finder 의 "사용 가능"(모듈 문서) — 못 읽으면 실제 빈 블록.
    let free = important_capacity(path).unwrap_or(sfs.f_bavail * block);
    (total > 0).then_some(Space { total, free })
}

/// 볼륨의 `volumeAvailableCapacityForImportantUsage`(바이트) — Finder 가 "사용 가능" 으로 보이는 값.
fn important_capacity(path: &Path) -> Option<u64> {
    let url = CFURL::from_path(path, true)?;
    let mut value: CFTypeRef = std::ptr::null();
    // SAFETY: Copy 규약 — 받은 값은 wrap_under_create_rule 로 감싸 Drop 에서 CFRelease 되게 한다. 키는 CoreFoundation 의 상수.
    let value = unsafe {
        let ok = CFURLCopyResourcePropertyForKey(
            url.as_concrete_TypeRef(),
            kCFURLVolumeAvailableCapacityForImportantUsageKey,
            &mut value,
            std::ptr::null_mut(),
        );
        if ok == 0 || value.is_null() {
            return None;
        }
        CFType::wrap_under_create_rule(value)
    };
    u64::try_from(value.downcast::<CFNumber>()?.to_i64()?).ok()
}

/// 볼륨 종류 — 설명을 못 얻으면 [`VolumeKind::Unknown`](아이콘만 일반 디스크, 목록에서 빠지지 않는다).
fn kind_of(session: Option<&DaSession>, mount: &Path) -> VolumeKind {
    let Some(description) = session.and_then(|session| session.describe(mount)) else {
        return VolumeKind::Unknown;
    };
    // SAFETY(아래 키들): DiskArbitration 이 내보내는 상수 — 프레임워크가 살아 있는 동안 유효하다.
    if description.bool_for(unsafe { kDADiskDescriptionVolumeNetworkKey }) == Some(true) {
        return VolumeKind::Network;
    }
    // 프로토콜은 "USB" / "Secure Digital" / "SATA" / "Thunderbolt" / "Virtual Interface" 등.
    let protocol = description.string_for(unsafe { kDADiskDescriptionDeviceProtocolKey }).unwrap_or_default();
    if protocol.contains("Secure Digital") {
        return VolumeKind::Sd;
    }
    if protocol.contains("USB") {
        return VolumeKind::Usb;
    }
    let media = description.string_for(unsafe { kDADiskDescriptionMediaKindKey }).unwrap_or_default();
    if ["CD", "DVD", "BD"].iter().any(|optical| media.contains(optical)) {
        return VolumeKind::Optical;
    }
    let ejectable = description.bool_for(unsafe { kDADiskDescriptionMediaEjectableKey }) == Some(true);
    let removable = description.bool_for(unsafe { kDADiskDescriptionMediaRemovableKey }) == Some(true);
    // USB·SD 가 아닌 외장(Thunderbolt SSD, 디스크 이미지 등) — 꺼내기 대상이다.
    if ejectable || removable { VolumeKind::External } else { VolumeKind::Internal }
}

/// 마운트 표 한 줄.
struct Mount {
    /// 마운트 자리.
    dir: PathBuf,
    /// `nobrowse` 가 없다.
    browsable: bool,
    /// 파일 시스템 이름(`smbfs`·`apfs` …).
    fs_type: String,
    /// 무엇을 붙였나 — SMB 는 `//사용자@서버/공유`.
    source: String,
}

/// 지금의 마운트 표. `MNT_NOWAIT` 는 서버에 갱신을 청하지 않고 커널에 있는 값을 준다.
fn mount_table() -> Vec<Mount> {
    // SAFETY: statfs 의 이름 칸은 커널이 NUL 로 끝낸 고정 길이 버퍼다.
    fn field(name: &[libc::c_char]) -> &[u8] {
        unsafe { CStr::from_ptr(name.as_ptr()) }.to_bytes()
    }

    // SAFETY: 버퍼가 널이면 마운트 개수만 돌려준다.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count <= 0 {
        return Vec::new();
    }
    let mut mounts = Vec::<libc::statfs>::with_capacity(count as usize);
    let bytes = count * std::mem::size_of::<libc::statfs>() as libc::c_int;
    // SAFETY: 버퍼를 `bytes` 만큼 잡아 두었고, 그새 마운트가 늘어도 이 크기까지만 채운다.
    let filled = unsafe { libc::getfsstat(mounts.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
    if filled <= 0 {
        return Vec::new();
    }
    // SAFETY: 돌려준 개수만큼 앞에서부터 채웠다.
    unsafe { mounts.set_len(filled as usize) };
    mounts
        .iter()
        .map(|mount| Mount {
            dir: PathBuf::from(OsStr::from_bytes(field(&mount.f_mntonname))),
            browsable: mount.f_flags & libc::MNT_DONTBROWSE as u32 == 0,
            fs_type: String::from_utf8_lossy(field(&mount.f_fstypename)).into_owned(),
            source: String::from_utf8_lossy(field(&mount.f_mntfromname)).into_owned(),
        })
        .collect()
}

/// DiskArbitration 세션 — 볼륨 여럿을 물을 때 하나를 같이 쓴다.
struct DaSession(CFType);

impl DaSession {
    fn new() -> Option<Self> {
        // SAFETY: Create 로 받은 것은 wrap_under_create_rule 로 감싸 Drop 에서 CFRelease 되게 한다.
        let session = unsafe { DASessionCreate(std::ptr::null()) };
        (!session.is_null()).then(|| Self(unsafe { CFType::wrap_under_create_rule(session as _) }))
    }

    /// 볼륨 설명 사전(마운트 경로 기준).
    fn describe(&self, mount: &Path) -> Option<Description> {
        let url = CFURL::from_path(mount, true)?;
        // SAFETY: Create·Copy 로 받은 것은 wrap_under_create_rule 로 감싸 Drop 에서 CFRelease 되게 한다.
        unsafe {
            let disk = DADiskCreateFromVolumePath(std::ptr::null(), self.0.as_CFTypeRef() as _, url.as_concrete_TypeRef());
            if disk.is_null() {
                return None;
            }
            let disk = CFType::wrap_under_create_rule(disk as _);
            let dictionary = DADiskCopyDescription(disk.as_CFTypeRef() as _);
            if dictionary.is_null() {
                return None;
            }
            Some(Description(CFDictionary::wrap_under_create_rule(dictionary as _)))
        }
    }
}

/// 볼륨 설명 사전 — 필요한 키만 꺼내 쓴다.
struct Description(CFDictionary);

impl Description {
    fn value_for(&self, key: CFStringRef) -> Option<CFType> {
        // SAFETY: 사전에서 꺼낸 값은 사전이 쥔다(Get 규약) — 복제해 수명을 뗀다.
        unsafe {
            let key = CFString::wrap_under_get_rule(key);
            self.0.find(key.as_CFTypeRef()).map(|value| CFType::wrap_under_get_rule(*value))
        }
    }

    fn string_for(&self, key: CFStringRef) -> Option<String> {
        self.value_for(key)?.downcast::<CFString>().map(|value| value.to_string())
    }

    fn bool_for(&self, key: CFStringRef) -> Option<bool> {
        self.value_for(key)?.downcast::<CFBoolean>().map(Into::into)
    }
}

// DiskArbitration 은 쓰는 함수가 셋뿐이라 직접 선언한다(별도 크레이트 의존 회피). core-foundation 이 감싸지 않은 URL 리소스 속성
// 조회도 같이(picell-gpui `mac_fs.rs` 와 같은 선언).
type CFErrorRef = *mut std::ffi::c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLCopyResourcePropertyForKey(url: CFURLRef, key: CFStringRef, value: *mut CFTypeRef, error: *mut CFErrorRef) -> u8;

    static kCFURLVolumeAvailableCapacityForImportantUsageKey: CFStringRef;
}

type DASessionRef = *const std::ffi::c_void;
type DADiskRef = *const std::ffi::c_void;
type CFAllocatorRef = *const std::ffi::c_void;
type CFDictionaryRef = *const std::ffi::c_void;

#[link(name = "DiskArbitration", kind = "framework")]
unsafe extern "C" {
    fn DASessionCreate(allocator: CFAllocatorRef) -> DASessionRef;
    fn DADiskCreateFromVolumePath(allocator: CFAllocatorRef, session: DASessionRef, path: CFURLRef) -> DADiskRef;
    fn DADiskCopyDescription(disk: DADiskRef) -> CFDictionaryRef;

    static kDADiskDescriptionDeviceProtocolKey: CFStringRef;
    static kDADiskDescriptionMediaEjectableKey: CFStringRef;
    static kDADiskDescriptionMediaKindKey: CFStringRef;
    static kDADiskDescriptionMediaRemovableKey: CFStringRef;
    static kDADiskDescriptionVolumeNetworkKey: CFStringRef;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smb_source_gives_the_share() {
        assert_eq!(smb_share("//me@192.168.0.4/S").as_deref(), Some("S"));
        assert_eq!(smb_share("//nas/My%20Photos").as_deref(), Some("My Photos"));
        assert_eq!(smb_share("/dev/disk4s1"), None);
    }

    #[test]
    fn eject_reason_names_the_blocking_program() {
        // 맥 실측 원문(디스크 이미지 위 파일을 `tail -f` 로 붙든 채 추출).
        let output = "Unmount of disk13 failed: at least one volume could not be unmounted\n\
                      Unmount was dissented by PID 47946 (/usr/bin/tail)\n\
                      Dissenter parent PPID 1 (/sbin/launchd)";
        assert_eq!(eject_reason(output).as_deref(), Some("사용 중인 프로그램: tail (PID 47946)"));
        assert_eq!(eject_reason("\n  Volume busy\nmore").as_deref(), Some("Volume busy"));
        assert_eq!(eject_reason(""), None);
    }

    #[test]
    fn boot_disk_free_space_is_finders_available() {
        let space = space(Path::new(BOOT_ROOT)).expect("부팅 디스크 용량");
        let sfs = statfs(Path::new(BOOT_ROOT)).expect("statfs");
        // Finder 값은 지울 수 있는 공간까지 쳐서 빈 블록보다 작지 않다.
        assert!(space.free >= sfs.f_bavail * u64::from(sfs.f_bsize) && space.free <= space.total);
    }

    #[test]
    fn boot_disk_comes_first() {
        let volumes = volumes();
        assert_eq!(volumes.first().map(|volume| volume.root.as_path()), Some(Path::new(BOOT_ROOT)));
    }
}
