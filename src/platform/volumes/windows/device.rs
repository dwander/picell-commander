//! 장치 — 볼륨(`\\.\E:`)·디스크를 열어 IOCTL 을 보내고, 드라이브 문자에서 디스크 장치 노드를 찾아 꺼낸다. picell-gpui
//! `services/win_device.rs`·`eject.rs` 를 옮겼다.
//!
//! 꺼내기는 탐색기의 "하드웨어 안전하게 제거" 와 같다 — 볼륨 단위 `IOCTL_STORAGE_EJECT_MEDIA` 는 카드 리더의 매체만 빼고 USB
//! 플래시 드라이브는 잘 안 빠지므로 **장치**(디스크의 부모 USB 노드)를 꺼낸다: 드라이브 문자 → 장치 번호(IOCTL) → 디스크
//! 인터페이스 열거로 같은 번호의 디스크 노드 → 그 부모 → `CM_Request_Device_EjectW`.

use super::drive::MAX_PATH;
use super::{from_wide, wide};
use crate::places::{EjectError, VolumeKind};
use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::path::Path;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_Parent, CM_Request_Device_EjectW, CR_REMOVE_VETOED, CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    PNP_VETO_TYPE, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    BusTypeMmc, BusTypeSd, BusTypeUsb, CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DISK_EXTENT, GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY, StorageDeviceProperty, VOLUME_DISK_EXTENTS,
};
use windows::core::PCWSTR;

/// 클라우드 가상 볼륨 SDK(CBFS)가 장치 설명에 적는 제조사 — 네이버 MYBOX 가 이걸로 드라이브를 붙인다. 실측값이 철자가 틀린
/// "Callback Techologies" 라 앞부분만 본다(고쳐져도 걸리게). 버스 종류는 가상 볼륨도 실제 버스처럼 꾸며 내므로 제조사를 먼저 본다.
const CLOUD_VOLUME_VENDOR: &[u8] = b"Callback Tec";
/// 장치 설명을 받을 버퍼 — 설명 구조체 뒤에 제조사·제품 문자열이 붙어 온다.
const DESCRIPTOR_BUF: usize = 1024;
/// 한 볼륨이 걸칠 디스크 수 상한 — 넘으면(버퍼 부족) 판정 실패로 둔다.
const MAX_EXTENTS: usize = 32;

/// 열린 장치 핸들 — 버려지면 닫힌다.
struct Device(HANDLE);

impl Device {
    /// 조회만 하는 핸들(접근 권한 0 — 관리자 권한 없이 열린다). `path` 는 NUL 로 끝나는 UTF-16.
    fn open(path: PCWSTR) -> Option<Self> {
        // SAFETY: NUL 로 끝나는 경로. 받은 핸들은 `Device` 가 쥐고 Drop 에서 닫는다.
        unsafe {
            CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)
        }
        .ok()
        .map(Self)
    }

    /// 볼륨 장치(`E:\` → `\\.\E:`).
    fn volume(root: &str) -> Option<Self> {
        let path = wide(format!(r"\\.\{}", root.get(..2)?));
        Self::open(PCWSTR(path.as_ptr()))
    }

    /// IOCTL 하나 — 돌려받은 바이트 수.
    ///
    /// # Safety
    /// `input`·`output` 은 그 IOCTL 이 기대하는 모양이어야 한다.
    unsafe fn ioctl<I, O>(&self, code: u32, input: Option<&I>, output: &mut O) -> Option<usize> {
        let mut returned = 0u32;
        // SAFETY: 두 버퍼 모두 크기와 함께 넘기고, 호출 동안 살아 있다.
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                input.map(|input| std::ptr::from_ref(input).cast::<c_void>()),
                input.map_or(0, |_| size_of::<I>() as u32),
                Some(std::ptr::from_mut(output).cast::<c_void>()),
                size_of::<O>() as u32,
                Some(&mut returned),
                None,
            )
        }
        .ok()?;
        Some(returned as usize)
    }

    /// 장치 번호(`\\.\PhysicalDrive<번호>` 의 번호).
    fn number(&self) -> Option<u32> {
        let mut number = STORAGE_DEVICE_NUMBER::default();
        // SAFETY: 입력 없이 STORAGE_DEVICE_NUMBER 하나를 받는다.
        unsafe { self.ioctl::<(), _>(IOCTL_STORAGE_GET_DEVICE_NUMBER, None, &mut number) }?;
        Some(number.DeviceNumber)
    }

    /// 버스 종류(STORAGE_DEVICE_DESCRIPTOR.BusType)로 가른 볼륨 종류.
    fn bus_kind(&self) -> Option<VolumeKind> {
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let mut buffer = AlignedBuffer([0; DESCRIPTOR_BUF]);
        // SAFETY: 질의 구조체를 넣고, 설명 구조체와 뒤따르는 문자열을 받을 버퍼를 넘긴다.
        let returned = unsafe { self.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, Some(&query), &mut buffer) }?;
        if returned < offset_of!(STORAGE_DEVICE_DESCRIPTOR, BusType) + size_of::<i32>() {
            return None;
        }
        // SAFETY: 버퍼는 설명 구조체보다 크고 8바이트로 정렬돼 있다. 길이는 위에서 확인했다.
        let descriptor = unsafe { std::ptr::read(buffer.0.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
        let vendor_at = descriptor.VendorIdOffset as usize;
        if vendor_at != 0 && buffer.0.get(vendor_at..returned).is_some_and(|vendor| vendor.starts_with(CLOUD_VOLUME_VENDOR)) {
            return Some(VolumeKind::Cloud);
        }
        let bus = descriptor.BusType;
        Some(if bus == BusTypeUsb {
            VolumeKind::Usb
        } else if bus == BusTypeSd || bus == BusTypeMmc {
            VolumeKind::Sd
        } else {
            // SATA·NVMe·SCSI·ATA·가상 디스크는 내장.
            VolumeKind::Internal
        })
    }

    /// 볼륨이 걸친 물리 디스크들의 버스 — 하나라도 이동식이면 그 종류, 전부 내장이면 내장. 볼륨 핸들이 버스를 모를 때(동적
    /// 디스크의 스트라이프·스팬 RAID — 볼륨이 디스크 하나에 얹혀 있지 않다) 쓴다.
    fn disks_bus_kind(&self) -> Option<VolumeKind> {
        let mut buffer = AlignedBuffer([0; offset_of!(VOLUME_DISK_EXTENTS, Extents) + size_of::<DISK_EXTENT>() * MAX_EXTENTS]);
        // SAFETY: 입력 없이 VOLUME_DISK_EXTENTS(뒤에 DISK_EXTENT 가 이어진다)를 받는다.
        let returned = unsafe { self.ioctl::<(), _>(IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, None, &mut buffer) }?;
        // SAFETY: 버퍼 앞은 VOLUME_DISK_EXTENTS 머리다.
        let count = unsafe { std::ptr::read(buffer.0.as_ptr().cast::<VOLUME_DISK_EXTENTS>()) }.NumberOfDiskExtents as usize;
        let extents_at = offset_of!(VOLUME_DISK_EXTENTS, Extents);
        if count == 0 || extents_at + count * size_of::<DISK_EXTENT>() > returned {
            return None;
        }
        let mut kind = VolumeKind::Internal;
        for i in 0..count {
            // SAFETY: 돌려받은 길이 안의 i 번째 DISK_EXTENT — 위에서 확인했다.
            let extent =
                unsafe { std::ptr::read_unaligned(buffer.0.as_ptr().add(extents_at + i * size_of::<DISK_EXTENT>()).cast::<DISK_EXTENT>()) };
            let path = wide(format!(r"\\.\PhysicalDrive{}", extent.DiskNumber));
            let bus = Self::open(PCWSTR(path.as_ptr()))?.bus_kind()?;
            if bus != VolumeKind::Internal {
                kind = bus;
            }
        }
        Some(kind)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `open` 이 연 핸들을 한 번만 닫는다.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// IOCTL 출력 버퍼 — 구조체로 읽을 수 있게 8바이트로 정렬한다.
#[repr(C, align(8))]
struct AlignedBuffer<const N: usize>([u8; N]);

/// 드라이브(`E:\`)의 버스 종류 — 못 읽으면 `None`.
pub fn bus_kind(root: &str) -> Option<VolumeKind> {
    let volume = Device::volume(root)?;
    volume.bus_kind().or_else(|| volume.disks_bus_kind())
}

/// 저장 장치 설명이 없는 볼륨인가 — 디스크·파티션 없이 파일 시스템 드라이버가 붙인 가상 볼륨(Google Drive 실측: 장치 설명
/// 질의가 실패한다). 볼륨을 못 열면 아니다.
pub fn is_virtual(root: &str) -> bool {
    Device::volume(root).is_some_and(|volume| volume.bus_kind().is_none())
}

/// 볼륨을 한 번 꺼내 본다.
pub fn eject(root: &Path) -> Result<(), EjectError> {
    let root = root.to_string_lossy();
    let number = Device::volume(&root)
        .and_then(|volume| volume.number())
        .ok_or_else(|| EjectError::hard("드라이브의 장치 번호를 읽지 못했습니다"))?;
    let disk = disk_with_number(number)
        .ok_or_else(|| EjectError::hard(format!("장치 번호 {number} 에 해당하는 디스크를 찾지 못했습니다")))?;
    let mut parent = 0u32;
    // SAFETY: 출력 칸 하나를 넘기는 조회.
    let cr = unsafe { CM_Get_Parent(&mut parent, disk, 0) };
    if cr != CR_SUCCESS {
        return Err(EjectError::hard(format!("장치의 상위 노드를 찾지 못했습니다 (CR {:#x})", cr.0)));
    }

    // ⚠ **veto 버퍼를 빼지 말 것.** 편의 인자가 아니라 동작을 가르는 스위치다 — MSDN: "If pszVetoName is NULL, the PnP manager
    // displays a message to the user … If pszVetoName is not NULL, the PnP manager does not display a message." 이 호출은
    // 백그라운드에서 하므로 그 메시지 경로로 가면 꺼내기가 실패한다(picell-gpui 실측: NULL 이던 동안 SD 카드 꺼내기가 늘 실패,
    // 버퍼를 넘기자 바로 성공). 길이도 문서가 MAX_PATH 를 요구한다. 덤으로 사유를 얻는다 — 열린 핸들이면 그 핸들을 쥔 장치
    // 인스턴스 경로가, 앱·서비스면 이름이 온다.
    let mut veto_type = PNP_VETO_TYPE(0);
    let mut veto_name = [0u16; MAX_PATH];
    // SAFETY: 출력 칸과 길이를 아는 버퍼.
    let cr = unsafe { CM_Request_Device_EjectW(parent, Some(&mut veto_type), Some(&mut veto_name[..]), 0) };
    if cr == CR_SUCCESS {
        return Ok(());
    }
    if cr != CR_REMOVE_VETOED {
        return Err(EjectError::hard(format!("장치 제거 요청이 실패했습니다 (CR {:#x})", cr.0)));
    }
    // veto — 누군가 붙들고 있다. 대개 몇 초 안에 풀린다.
    let label = veto_label(veto_type);
    let name = from_wide(&veto_name);
    Err(EjectError::busy(if name.is_empty() { label.to_string() } else { format!("{label} ({name})") }))
}

/// `PNP_VETO_TYPE` → 사유. 값은 cfgmgr32 열거형 차례 그대로다.
fn veto_label(veto: PNP_VETO_TYPE) -> &'static str {
    match veto.0 {
        2 => "레거시 장치가 물려 있음",
        3 => "장치를 닫는 중",
        4 => "앱이 사용 중",
        5 => "서비스가 사용 중",
        6 => "파일/폴더가 열려 있음",
        7 => "장치가 제거를 거부",
        8 => "드라이버가 제거를 거부",
        9 => "잘못된 제거 요청",
        10 => "전원 상태 때문에 제거 불가",
        11 => "제거할 수 없는 장치",
        12 => "레거시 드라이버가 물려 있음",
        13 => "권한 부족",
        _ => "알 수 없는 이유",
    }
}

/// 장치 번호가 `number` 인 디스크의 장치 노드(DEVINST) — 디스크 인터페이스를 열거해 찾는다.
fn disk_with_number(number: u32) -> Option<u32> {
    // SAFETY: 디스크 인터페이스 클래스의 장치 정보 집합 — 아래에서 한 번 해제한다.
    let devinfo = unsafe {
        SetupDiGetClassDevsW(Some(&GUID_DEVINTERFACE_DISK), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    }
    .ok()?;
    let found = (0..)
        .map_while(|index| disk_interface(devinfo, index))
        .find_map(|(disk_number, devinst)| (disk_number == Some(number)).then_some(devinst));
    // SAFETY: 위에서 얻은 집합을 한 번만 해제한다.
    let _ = unsafe { SetupDiDestroyDeviceInfoList(devinfo) };
    found
}

/// 디스크 인터페이스 `index` 번째의 (장치 번호 — 못 읽으면 `None`, DEVINST). 더 없으면 `None`.
fn disk_interface(devinfo: HDEVINFO, index: u32) -> Option<(Option<u32>, u32)> {
    let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
    // SAFETY: cbSize 를 채운 구조체 하나를 넘긴다.
    unsafe { SetupDiEnumDeviceInterfaces(devinfo, None, &GUID_DEVINTERFACE_DISK, index, &mut interface) }.ok()?;
    // 필요한 버퍼 크기부터 묻는다(버퍼 부족 오류와 함께 크기를 채운다).
    let mut required = 0u32;
    // SAFETY: 버퍼 없이 크기만 묻는다.
    let _ = unsafe { SetupDiGetDeviceInterfaceDetailW(devinfo, &interface, None, 0, Some(&mut required), None) };
    let path_at = offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath);
    if (required as usize) <= path_at {
        return Some((None, 0));
    }
    // u64 칸으로 잡아 구조체 정렬을 맞춘다.
    let mut buffer = vec![0u64; (required as usize).div_ceil(size_of::<u64>())];
    let detail = buffer.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    // SAFETY: 버퍼는 `required` 바이트 이상이고 정렬돼 있다. cbSize 는 고정 부분 크기다(문자열 길이가 아니다).
    unsafe { (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32 };
    let mut devinfo_data = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
    // SAFETY: 위 버퍼와 그 크기, cbSize 를 채운 장치 정보 구조체.
    let filled =
        unsafe { SetupDiGetDeviceInterfaceDetailW(devinfo, &interface, Some(detail), required, None, Some(&mut devinfo_data)) };
    if filled.is_err() {
        return Some((None, 0));
    }
    // SAFETY: DevicePath 는 버퍼 안에서 NUL 로 끝나는 장치 경로다.
    let path = PCWSTR(unsafe { std::ptr::addr_of!((*detail).DevicePath) }.cast::<u16>());
    let number = Device::open(path).and_then(|disk| disk.number());
    Some((number, devinfo_data.DevInst))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_drive_resolves_to_its_disk() {
        // 시스템 드라이브는 늘 있다 — 볼륨 열기·장치 번호 IOCTL·디스크 인터페이스 열거·부모 노드까지, 꺼내기가 타는 길이
        // 살아 있는지(꺼내지는 않는다).
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let number = Device::volume(&system).and_then(|volume| volume.number()).expect("시스템 볼륨의 장치 번호");
        let disk = disk_with_number(number).expect("디스크 인터페이스에서 같은 번호의 디스크");
        let mut parent = 0u32;
        assert_eq!(unsafe { CM_Get_Parent(&mut parent, disk, 0) }, CR_SUCCESS);
        assert!(bus_kind(&system).is_some_and(|kind| !kind.is_ejectable()));
    }
}
