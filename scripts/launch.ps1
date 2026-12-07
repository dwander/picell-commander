# PicellCommander 자동화 인스턴스 실행 (Windows) — 격리 폴더 + 자동화 채널(가상 입력·가상 커서).
# (picell-gpui 의 run-app 스크립트에서 가져왔다. 사용법은 .claude/skills/run-app/SKILL.md)
#
# 창은 포커스 없이 뜬다(사용자가 쓰던 창을 가로채지 않는다). 조작은 ctl.ps1 로 한다. 끝낼 땐 출력된 pid 를 Stop-Process.
param(
  # 접속 정보·앱 출력을 둘 격리 폴더. 기본: <target>\automation-data
  [string]$DataDir = "",
  # 빌드 프로필 — 기본 debug
  [string]$Profile = "debug",
  # 소스보다 오래된 exe 로도 띄운다 — 일부러 옛 빌드를 볼 때만
  [switch]$AllowStale,
  # 지난 실행의 창 배치(window.json)·칸 너비(layout.json)를 남긴다 — 복원을 볼 때만. 기본은 지워서 늘 같은 자리·크기·너비로 연다.
  [switch]$KeepState
)

$repo = (Resolve-Path "$PSScriptRoot\..").Path
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo "target" }
if (-not $DataDir) { $DataDir = Join-Path $target "automation-data" }
$DataDir = [IO.Path]::GetFullPath($DataDir)   # 앱은 절대 경로만 받는다
New-Item -ItemType Directory -Force $DataDir | Out-Null
$endpoint = Join-Path $DataDir "automation.json"

# 같은 격리 폴더로 떠 있는 옛 인스턴스는 먼저 끝낸다 — 접속 파일이 엇갈린다.
if (Test-Path $endpoint) {
  $old = Get-Content $endpoint -Raw | ConvertFrom-Json
  $prev = Get-Process -Id $old.pid -ErrorAction SilentlyContinue
  if ($prev -and $prev.ProcessName -eq "PicellCommander") {
    Stop-Process -Id $old.pid -Force
    $prev.WaitForExit(5000) | Out-Null
  }
  Remove-Item $endpoint -Force
}
if (-not $KeepState) {
  foreach ($state in "window.json", "layout.json") { Remove-Item (Join-Path $DataDir $state) -Force -ErrorAction SilentlyContinue }
}

$exe = Join-Path $target "$Profile\PicellCommander.exe"
$build = if ($Profile -eq "debug") { "cargo build" } else { "cargo build --profile $Profile" }
if (-not (Test-Path $exe)) { Write-Error "$Profile 빌드가 없다 — $build 먼저"; exit 1 }
# 소스가 exe 보다 새것이면 옛 빌드로 확인하게 된다(picell-gpui 에서 앱 확인 세 묶음이 이렇게 무효가 됐다).
if (-not $AllowStale) {
  $built = (Get-Item $exe).LastWriteTimeUtc
  $newer = Get-ChildItem -Path (Join-Path $repo "src"), (Join-Path $repo "assets") -Recurse -File -ErrorAction SilentlyContinue |
    Where-Object { $_.LastWriteTimeUtc -gt $built } | Select-Object -First 1
  if (-not $newer -and (Get-Item (Join-Path $repo "Cargo.toml")).LastWriteTimeUtc -gt $built) { $newer = Get-Item (Join-Path $repo "Cargo.toml") }
  if ($newer) { Write-Error "$Profile 빌드가 소스보다 오래됐다($($newer.FullName)) — $build 먼저 (일부러 옛 빌드면 -AllowStale)"; exit 1 }
}

# 자식 프로세스에만 물려줄 환경변수 — 이 셸에는 남기지 않는다.
$env:COMMANDER_TEST_DATA_DIR = $DataDir
$env:COMMANDER_AUTOMATION = "1"
try {
  # 디버그 빌드는 콘솔 앱이라 그냥 띄우면 **새 콘솔 창이 떠서 포커스를 가져간다**. 콘솔을 만들지 않고 출력은 파일로.
  # (파일로 돌리지 않으면 자식이 이 셸의 출력 파이프를 물고 있어 스크립트가 앱 종료까지 안 끝난다.)
  $p = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru -NoNewWindow `
    -RedirectStandardOutput (Join-Path $DataDir "stdout.log") -RedirectStandardError (Join-Path $DataDir "stderr.log")
} finally {
  Remove-Item Env:COMMANDER_TEST_DATA_DIR, Env:COMMANDER_AUTOMATION -ErrorAction SilentlyContinue
}

# 앱이 포트를 열고 접속 파일을 쓸 때까지
$deadline = (Get-Date).AddSeconds(30)
while (-not (Test-Path $endpoint)) {
  if ($p.HasExited) { Write-Error "앱이 시작 중에 종료됐다 (exit $($p.ExitCode)) — $DataDir\stderr.log"; exit 1 }
  if ((Get-Date) -gt $deadline) { Write-Error "30초 안에 자동화 채널이 열리지 않았다"; exit 1 }
  Start-Sleep -Milliseconds 200
}
$info = Get-Content $endpoint -Raw | ConvertFrom-Json
Write-Output "launched pid=$($p.Id) port=$($info.port) data=$DataDir (앱 출력: stdout.log / stderr.log)"
