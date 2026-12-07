//! [`super`] 의 그 밖의 OS 구현 — 루트 하나만 볼륨으로 두고, 클라우드·배포판·꺼내기는 없다.

use crate::places::{EjectError, Place, Volume, VolumeKind};
use std::path::Path;

pub fn volumes() -> Vec<Volume> {
    vec![Volume { name: "루트".into(), root: "/".into(), kind: VolumeKind::Internal, space: None }]
}

pub fn cloud_folders() -> Vec<Place> {
    Vec::new()
}

pub fn linux_roots() -> Vec<Place> {
    Vec::new()
}

pub fn eject(_root: &Path) -> Result<(), EjectError> {
    Err(EjectError::hard("이 운영체제에서는 꺼내기를 지원하지 않습니다"))
}
