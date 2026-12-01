# 자동화 인스턴스에 명령을 보낸다 (Windows) — 진짜 커서·키보드·포커스를 건드리지 않는다.
#
#   ctl.ps1 click 812 440                  ctl.ps1 key escape
#   ctl.ps1 drag 400 24 -300 500 20        ctl.ps1 shot C:\...\01.png
#   ctl.ps1 -Batch "click 10 20","key escape","shot C:\...\02.png"   (한 연결로 여러 명령)
#
# 명령 문법은 src/dev_automation/protocol.rs 모듈 문서. 좌표는 shot PNG 의 픽셀 좌표 그대로.
# 응답은 한 줄씩 `ok [JSON]` / `err <사유>`. err 가 나오면 거기서 멈추고 exit 1.
# 위치 바인딩을 끈다 — 안 끄면 `ctl.ps1 shot a.png` 의 shot 이 -Batch, 경로가 -DataDir 로 들어간다.
[CmdletBinding(PositionalBinding = $false)]
param(
  [string[]]$Batch,
  [string]$DataDir = "",
  [Parameter(ValueFromRemainingArguments)][string[]]$Command
)

$repo = (Resolve-Path "$PSScriptRoot\..").Path
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $repo "target" }
if (-not $DataDir) { $DataDir = Join-Path $target "automation-data" }
$endpoint = Join-Path ([IO.Path]::GetFullPath($DataDir)) "automation.json"
if (-not (Test-Path $endpoint)) { Write-Error "자동화 인스턴스가 없다 — launch.ps1 먼저"; exit 1 }
$info = Get-Content $endpoint -Raw | ConvertFrom-Json
if (-not (Get-Process -Id $info.pid -ErrorAction SilentlyContinue)) {
  Write-Error "자동화 인스턴스(pid $($info.pid))가 종료됐다 — launch.ps1 로 다시 띄울 것"; exit 1
}

$lines = @()
if ($Batch) { $lines += $Batch }
if ($Command) { $lines += ($Command -join ' ') }
if (-not $lines) { Write-Error "보낼 명령이 없다"; exit 1 }

# shot 경로는 앱 프로세스의 작업 폴더가 아니라 **여기** 기준으로 풀어 절대 경로로 보낸다.
$lines = $lines | ForEach-Object {
  if ($_ -match '^\s*shot\s+(--no-cursor\s+)?(.+)$') {
    $path = [IO.Path]::GetFullPath($Matches[2].Trim(), (Get-Location).Path)
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    "shot $($Matches[1])$path"
  } else { $_ }
}

$client = [Net.Sockets.TcpClient]::new("127.0.0.1", [int]$info.port)
$client.ReceiveTimeout = 60000   # hold 등 긴 명령도 기다린다
$stream = $client.GetStream()
$utf8 = [Text.UTF8Encoding]::new($false)   # BOM 이 붙으면 첫 줄(auth) 비교가 깨진다
$writer = [IO.StreamWriter]::new($stream, $utf8); $writer.NewLine = "`n"; $writer.AutoFlush = $true
$reader = [IO.StreamReader]::new($stream, $utf8)

$code = 0
try {
  $writer.WriteLine("auth $($info.token)")
  $hello = $reader.ReadLine()
  if ($hello -ne "ok") { Write-Error "인증 실패: $hello"; exit 1 }
  foreach ($line in $lines) {
    $writer.WriteLine($line)
    $reply = $reader.ReadLine()
    Write-Output "$line -> $reply"
    if ($reply -notlike "ok*") { $code = 1; break }
  }
} finally {
  $client.Close()
}
exit $code
