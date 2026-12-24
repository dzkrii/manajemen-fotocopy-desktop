param(
    [string]$AppExe,
    [string]$MakeNSIS
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
if (-not $AppExe) {
    $AppExe = Join-Path $root 'target/release/fotocopy-app.exe'
}
$appPath = (Resolve-Path -LiteralPath $AppExe).Path
$manifest = Get-Content -LiteralPath (Join-Path $root 'crates/app/Cargo.toml') -Raw
if ($manifest -notmatch '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"') {
    throw 'Versi aplikasi tidak ditemukan di crates/app/Cargo.toml.'
}
$version = $Matches[1]
$dist = New-Item -ItemType Directory -Force (Join-Path $root 'dist')
$installer = Join-Path $dist.FullName 'fotocopy-setup-windows-x86_64.exe'
$toolsDir = $null

try {
    if (-not $MakeNSIS) {
        $toolsDir = New-Item -ItemType Directory (Join-Path ([IO.Path]::GetTempPath()) "fotocopy-nsis-$([guid]::NewGuid())")
        $archive = Join-Path $toolsDir.FullName 'nsis.zip'
        $url = 'https://github.com/tauri-apps/binary-releases/releases/download/nsis-3.13/nsis-3.13.zip'
        Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing
        if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne 'BA63DFFC4410EE89193E1CB5A41989991BD77C61068DA17E3156D136B7B0B3D8') {
            throw 'Checksum unduhan NSIS tidak cocok.'
        }
        Expand-Archive -LiteralPath $archive -DestinationPath $toolsDir.FullName
        $MakeNSIS = Join-Path $toolsDir.FullName 'nsis-3.13/makensis.exe'
    }

    & $MakeNSIS /WX /V2 "/DAPP_VERSION=$version" "/DAPP_BINARY=$appPath" "/DOUTPUT_FILE=$installer" (Join-Path $PSScriptRoot 'installer.nsi')
    if ($LASTEXITCODE -ne 0) {
        throw "Pembuatan installer gagal (NSIS: $LASTEXITCODE)."
    }
    Write-Host "Installer: $installer"
} finally {
    if ($toolsDir) {
        Remove-Item -LiteralPath $toolsDir.FullName -Recurse -Force
    }
}
