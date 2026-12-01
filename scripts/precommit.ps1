# 커밋 관문 (Windows) — CLAUDE.md "커밋 전 체크" 중 기계가 판정할 수 있는 것을 돌린다. git pre-commit 훅이 부른다.
# (picell-gpui 의 같은 이름 스크립트에서 가져왔다.)
#
#   0. git diff --cached --check                 — 공백·줄바꿈 사고 (모든 커밋)
#   1. cargo clippy --all-targets                — 앱 경고 0 (check · check --tests 를 겸한다)
#   2. cargo test                                — 소스 규칙(src/source_rules.rs)과 순수 로직 단위 테스트
#   3. 문서 링크(rustdoc)                         — 앱 경고 0 — 이름을 바꾸면 그 이름을 가리키던 `[링크]` 가 조용히 깨진다
#   4. 맥 대상 교차 체크(scripts/check-mac.ps1)  — 맥 cfg 코드가 여기서 안 보이는 채로 깨지지 않게 (테스트 구성까지)
#
# 1~4 는 코드(.rs·Cargo·.cargo)가 바뀐 커밋에서만 돈다. 앱 실행 확인·사용자 확인은 여기 없다(CLAUDE.md 그대로).
$ErrorActionPreference = 'Stop'
# 훅은 Git Bash 가 띄운다 — 콘솔 기본 코드 페이지(cp949)로 내보내면 한글이 깨진다.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step([string]$name, [scriptblock]$body) {
    Write-Host "[관문] $name"
    & $body
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[관문] 실패: $name — 고친 뒤 다시 커밋한다 (CLAUDE.md 커밋 전 체크)"
        exit 1
    }
}

Step '공백·줄바꿈' { git diff --cached --check }

$staged = git diff --cached --name-only
$code = @($staged | Where-Object { $_ -match '\.rs$|(^|/)Cargo\.(toml|lock)$|^\.cargo/' })
if (-not $code) {
    Write-Host '[관문] 코드 변경이 없는 커밋 — 빌드 검사는 건너뜀'
    exit 0
}

# 앱 크레이트 경고만 센다 — 경로 의존 포크의 경고는 우리 몫이 아니다.
function RunNoAppWarnings([string[]]$command) {
    $lines = & cargo @command 2>&1 | ForEach-Object { "$_" }
    $exit = $LASTEXITCODE
    $lines | Where-Object { $_ -match '^(warning|error)|^\s+--> ' } | Write-Host
    if ($exit -ne 0) { $global:LASTEXITCODE = $exit; return }
    if ($lines | Select-String -Pattern '^warning: `picell-commander` .* generated \d+ warning') {
        Write-Host '[관문] 앱 경고가 있다 — 경고 0 이 규칙이다'
        $global:LASTEXITCODE = 1; return
    }
    $global:LASTEXITCODE = 0
}

Step 'cargo clippy --all-targets' { RunNoAppWarnings @('clippy', '--all-targets') }
Step 'cargo test (소스 규칙·단위 테스트)' {
    cargo test -q 2>&1 | ForEach-Object { "$_" } | Where-Object { $_ -match '^\[|panicked|test result|^error|FAILED' } | Write-Host
}
Step '문서 링크 (rustdoc)' { RunNoAppWarnings @('doc', '--no-deps', '--document-private-items') }
Step '맥 대상 교차 체크' { & "$PSScriptRoot\check-mac.ps1" *> $null; if ($LASTEXITCODE -ne 0) { & "$PSScriptRoot\check-mac.ps1" } }
Step '맥 대상 교차 체크 --tests' { & "$PSScriptRoot\check-mac.ps1" --tests *> $null; if ($LASTEXITCODE -ne 0) { & "$PSScriptRoot\check-mac.ps1" --tests } }
Write-Host '[관문] 통과'
exit 0
