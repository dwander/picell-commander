# Windows 에서 macOS 대상 cargo check — 앱의 macOS cfg 코드(façade 의 맥 갈래)를 맥 없이 타입 검사한다 (규칙 12).
#
#   .\scripts\check-mac.ps1            # 앱 크레이트
#   .\scripts\check-mac.ps1 --tests    # 테스트까지
#
# 링크·실행·Metal 셰이더는 보지 않는다(cargo check 는 링크하지 않는다). C 의존은 진짜로 컴파일하지 않고
# 가짜 컴파일러(scripts\cross-check\fake-cc.cmd)가 빈 오브젝트만 만든다. 결과는 target\aarch64-apple-darwin 에
# 따로 쌓여 평소 빌드와 섞이지 않는다. (picell-gpui 의 같은 이름 스크립트에서 가져왔다.)
param([Parameter(ValueFromRemainingArguments = $true)] [string[]]$CargoArgs)
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$shims = Join-Path $PSScriptRoot 'cross-check'
$target = 'aarch64-apple-darwin'
$envName = $target -replace '-', '_'

# 대상별 C 도구 — 이름에 대상이 들어가 평소(Windows 대상) 빌드에는 닿지 않는다.
Set-Item "env:CC_$envName" (Join-Path $shims 'fake-cc.cmd')
Set-Item "env:CXX_$envName" (Join-Path $shims 'fake-cc.cmd')
Set-Item "env:AR_$envName" (Join-Path $shims 'fake-ar.cmd')

Push-Location $root
try {
    # 맥 호스트에서만 만드는 빌드 산출물(gpui_apple 의 Metal 셰이더 `shaders.metallib`)은 Windows 에서 생기지 않아
    # `include_bytes!` 가 실패한다. 체크에는 내용이 필요 없으니 그 자리에 빈 파일을 두고 한 번 더 돈다.
    $buildRoot = [regex]::Escape((Join-Path $root "target\$target"))
    for ($attempt = 0; $attempt -lt 3; $attempt++) {
        $output = cargo check --target $target @CargoArgs 2>&1 | ForEach-Object { "$_" } | Tee-Object -Variable lines
        $output | Write-Host
        if ($LASTEXITCODE -eq 0) {
            # 경고 0 이 규칙이다. 포크 빌드 스크립트의 호스트 cfg 경고는 우리 몫이 아니라 앱 크레이트만 센다.
            $appWarnings = $lines | Select-String -Pattern '^warning: `picell-commander` .* generated (\d+) warning'
            if ($appWarnings) {
                Write-Host "[check-mac] 앱 경고가 있다 — 맥에서도 경고 0 이어야 한다"
                exit 1
            }
            exit 0
        }
        $missing = $lines | Select-String -Pattern "couldn't read ``([^``]+)``" -AllMatches |
            ForEach-Object { $_.Matches } | ForEach-Object { $_.Groups[1].Value -replace '/', '\' } |
            Where-Object { $_ -match "^$buildRoot\\.+\\out\\" -and -not (Test-Path $_) } | Sort-Object -Unique
        if (-not $missing) { exit 1 }
        foreach ($file in $missing) {
            Write-Host "[check-mac] 맥 호스트 전용 산출물 자리에 빈 파일: $file"
            New-Item -ItemType File -Force $file | Out-Null
        }
    }
    exit 1
} finally {
    Pop-Location
}
