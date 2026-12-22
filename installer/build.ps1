$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = (Select-String -Path "$root\Cargo.toml" -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = "$root\target\dist"
$env:RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"
if (Test-Path $dist) { Remove-Item "$dist\*" -Force }
cargo test --release --manifest-path "$root\Cargo.toml"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --release --manifest-path "$root\Cargo.toml"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /Q "/DAppVersion=$version" "$PSScriptRoot\stillpad.iss"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --release --features portable --manifest-path "$root\Cargo.toml" --target-dir "$root\target\portable"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item "$root\target\portable\release\stillpad.exe" "$dist\Stillpad-portable-$version.exe"
Get-ChildItem $dist
