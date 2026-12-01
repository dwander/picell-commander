//! 자동화 서버 — 127.0.0.1 임시 포트에서 한 줄 명령을 받아 메인 스레드 드라이버로 넘긴다.
//!
//! 접속 절차: 연결 → `auth <토큰>` → 명령 한 줄마다 응답 한 줄(`ok [JSON]` / `err <사유>`).
//! 포트·토큰·PID 는 격리 폴더의 [`ENDPOINT_FILE`] 에 적는다.
//!
//! 첫 줄 토큰 검사는 **브라우저 방어**이기도 하다 — 웹 페이지는 localhost 에 요청을 보낼 수
//! 있는데, 그 첫 줄은 언제나 HTTP 요청 줄이라 여기서 끊긴다.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::channel::mpsc::{self, UnboundedSender};
use gpui::App;
use serde_json::{Value, json};

use super::capture;
use super::driver::{self, Op, Outcome, Request};
use super::protocol::{self, Command};

/// 접속 정보 파일 이름 (격리 폴더 안). `scripts/ctl.ps1`·`ctl.sh` 가 읽는다.
const ENDPOINT_FILE: &str = "automation.json";
/// 클라이언트가 아무것도 안 보내고 붙잡고 있을 때 끊는 시간 — 다음 클라이언트를 막지 않게.
const IDLE_TIMEOUT: Duration = Duration::from_secs(120);
/// 명령 한 줄 상한 — `type` 텍스트·긴 경로를 넉넉히 담고도 남는다.
const MAX_LINE_BYTES: u64 = 64 * 1024;
/// 방금 그린 프레임을 DWM 이 합성할 시간 (vblank 두어 번). 없으면 한 프레임 전 화면이 찍힐 수 있다.
const COMPOSE_SETTLE: Duration = Duration::from_millis(40);

pub fn start(cx: &mut App) -> Result<(), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = random_token();

    let dir = super::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let endpoint = dir.join(ENDPOINT_FILE);
    let info = json!({ "pid": std::process::id(), "port": port, "token": token });
    std::fs::write(&endpoint, info.to_string()).map_err(|e| e.to_string())?;

    let (tx, rx) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("commander-automation".into())
        .spawn(move || serve(listener, &token, &tx))
        .map_err(|e| e.to_string())?;
    cx.spawn(async move |cx| driver::run(rx, cx).await).detach();

    eprintln!("[자동화] 127.0.0.1:{port} 대기 — {}", endpoint.display());
    Ok(())
}

/// 클라이언트는 한 번에 하나씩 받는다 — 명령이 섞이면 프레임 대기의 의미가 없어진다.
fn serve(listener: TcpListener, token: &str, tx: &UnboundedSender<Request>) {
    for stream in listener.incoming() {
        if tx.is_closed() {
            return;
        }
        if let Ok(stream) = stream {
            let _ = handle_client(stream, token, tx);
        }
    }
}

fn handle_client(stream: TcpStream, token: &str, tx: &UnboundedSender<Request>) -> io::Result<()> {
    stream.set_read_timeout(Some(IDLE_TIMEOUT))?;
    let mut out = stream.try_clone()?;
    let mut reader = BufReader::new(stream);

    let authorized = read_line(&mut reader)?.is_some_and(|line| line.trim() == format!("auth {token}"));
    if !authorized {
        return writeln!(out, "err 인증 실패");
    }
    writeln!(out, "ok")?;

    while let Some(line) = read_line(&mut reader)? {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match protocol::parse(&line) {
            Err(e) => Err(e),
            Ok(Command::Shot { path, cursor }) => shot(tx, path, cursor),
            Ok(command) => match request(tx, Op::Run(command)) {
                Ok(Outcome::Json(value)) => Ok(value),
                Ok(Outcome::Capture(_)) => Err("예상하지 못한 응답".into()),
                Err(e) => Err(e),
            },
        };
        match reply {
            Ok(Value::Null) => writeln!(out, "ok")?,
            Ok(value) => writeln!(out, "ok {value}")?,
            Err(e) => writeln!(out, "err {}", e.replace(['\r', '\n'], " "))?,
        }
        out.flush()?;
    }
    Ok(())
}

/// 한 줄 읽기 — 길이 상한이 있다. `lines()` 는 줄바꿈이 올 때까지 끝없이 쌓으므로, 인증 전의
/// 상대가 줄바꿈 없이 계속 보내면 메모리를 다 먹는다.
fn read_line(reader: &mut BufReader<TcpStream>) -> io::Result<Option<String>> {
    let mut buf = Vec::new();
    let read = reader.by_ref().take(MAX_LINE_BYTES).read_until(b'\n', &mut buf)?;
    if read == 0 {
        return Ok(None);
    }
    if !buf.ends_with(b"\n") && read as u64 == MAX_LINE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "줄이 너무 길다"));
    }
    let line = String::from_utf8_lossy(&buf);
    Ok(Some(line.trim_end_matches(['\r', '\n']).to_string()))
}

/// 메인 스레드에 일을 넘기고 끝날 때까지 기다린다 (이 스레드는 자동화 전용이라 막혀도 된다).
fn request(tx: &UnboundedSender<Request>, op: Op) -> Result<Outcome, String> {
    let (reply, answer) = std::sync::mpsc::channel();
    tx.unbounded_send(Request { op, reply }).map_err(|_| "앱이 종료 중이다".to_string())?;
    answer.recv().map_err(|_| "앱이 응답 없이 끊겼다".to_string())?
}

/// 준비(메인 스레드) → 캡처(이 스레드) → 오버레이 복구(메인 스레드).
/// 캡처를 메인 스레드에서 하면 안 되는 이유는 capture.rs 모듈 문서.
fn shot(tx: &UnboundedSender<Request>, path: PathBuf, cursor: bool) -> Result<Value, String> {
    let Outcome::Capture(target) = request(tx, Op::PrepareShot { cursor })? else {
        return Err("예상하지 못한 응답".into());
    };
    std::thread::sleep(COMPOSE_SETTLE);
    let saved = capture::save_client_png(target.native, &path);
    if let Some(previous) = target.restore_display {
        let _ = request(tx, Op::RestoreDisplay(previous));
    }
    let (width, height) = saved?;
    Ok(json!({ "path": path, "width": width, "height": height, "scale": target.scale }))
}

/// 접속 토큰 — 표준 라이브러리의 해시 시드(OS 난수)를 빌려 128비트를 만든다.
/// 개발 빌드 전용 루프백 통로라 암호학적 용도는 아니고, "모르는 쪽이 못 붙는다" 만 보장하면 된다.
fn random_token() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let part = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        hasher.write_u128(nanos);
        hasher.write_u32(std::process::id());
        hasher.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}
