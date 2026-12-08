//! 앱 에셋 소스 — 앱 자체 아이콘(`assets/icons`)을 먼저 찾고, 없으면 `gpui-component-assets`(Kit 기본
//! 아이콘)으로 넘긴다.
//!
//! 새 아이콘은 `../lucide-icons/<name>.svg` 를 `assets/icons/` 로 복사하고 [`AppIcon`] 에 변형을 늘린다
//! (규칙 14 — Kit 포크의 icons 디렉터리에 앱 전용 아이콘을 넣지 않는다).

use gpui::{AssetSource, Result, SharedString};
use gpui_component::IconNamed;
use rust_embed::RustEmbed;
use std::borrow::Cow;

#[derive(RustEmbed)]
#[folder = "assets"]
#[include = "icons/**/*.svg"]
struct AppAssets;

/// 앱 아이콘 우선 → Kit 기본 에셋 폴백. `application().with_assets(Assets)` 로 등록한다.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(file) = AppAssets::get(path) {
            return Ok(Some(file.data));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = gpui_component_assets::Assets.list(path)?;
        items.extend(AppAssets::iter().filter(|p| p.starts_with(path)).map(SharedString::from));
        Ok(items)
    }
}

/// 앱 전용 아이콘 — `Icon::new(AppIcon::Folder)` 처럼 타입으로 참조한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppIcon {
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    CardSim,
    ChevronDown,
    ChevronRight,
    ClipboardPaste,
    Cloud,
    Columns,
    Command,
    Copy,
    Disc,
    Download,
    Eject,
    Ellipsis,
    Eye,
    FileText,
    Folder,
    FolderOpen,
    HardDrive,
    House,
    Image,
    Inbox,
    LayoutGrid,
    List,
    Monitor,
    Moon,
    Music,
    PanelLeft,
    Pencil,
    Plus,
    Refresh,
    Scissors,
    Search,
    Server,
    Settings,
    Share,
    SquareTerminal,
    Sun,
    Trash,
    Usb,
    Video,
    X,
}

impl IconNamed for AppIcon {
    fn path(self) -> SharedString {
        let name = match self {
            AppIcon::ArrowLeft => "arrow-left",
            AppIcon::ArrowRight => "arrow-right",
            AppIcon::ArrowUp => "arrow-up",
            AppIcon::CardSim => "card-sim",
            AppIcon::ChevronDown => "chevron-down",
            AppIcon::ChevronRight => "chevron-right",
            AppIcon::ClipboardPaste => "clipboard-paste",
            AppIcon::Cloud => "cloud",
            AppIcon::Columns => "columns-2",
            AppIcon::Command => "command",
            AppIcon::Copy => "copy",
            AppIcon::Disc => "disc",
            AppIcon::Download => "download",
            // lucide 에 없다 — picell-gpui 의 앱 아이콘(lucide 결)을 가져왔다.
            AppIcon::Eject => "eject",
            AppIcon::Ellipsis => "ellipsis",
            AppIcon::Eye => "eye",
            AppIcon::FileText => "file-text",
            AppIcon::Folder => "folder",
            AppIcon::FolderOpen => "folder-open",
            AppIcon::HardDrive => "hard-drive",
            AppIcon::House => "house",
            AppIcon::Image => "image",
            AppIcon::Inbox => "inbox",
            AppIcon::LayoutGrid => "layout-grid",
            AppIcon::List => "list",
            AppIcon::Monitor => "monitor",
            AppIcon::Moon => "moon",
            AppIcon::Music => "music",
            AppIcon::PanelLeft => "panel-left",
            AppIcon::Pencil => "pencil-line",
            AppIcon::Plus => "plus",
            AppIcon::Refresh => "rotate-cw",
            AppIcon::Scissors => "scissors",
            // 손잡이가 긴 돋보기 — lucide 돋보기는 손잡이가 짧아 검색으로 못 알아본다(picell-gpui 에서 가져왔다, 사용자 결정).
            AppIcon::Search => "search-long",
            AppIcon::Server => "server",
            AppIcon::Settings => "settings",
            AppIcon::Share => "share-2",
            AppIcon::SquareTerminal => "square-terminal",
            AppIcon::Sun => "sun",
            AppIcon::Trash => "trash-2",
            AppIcon::Usb => "usb",
            AppIcon::Video => "video",
            AppIcon::X => "x",
        };
        format!("icons/{name}.svg").into()
    }
}
