$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$repo = if ($env:UXUXX_REPO) { $env:UXUXX_REPO } else { "uxuxx/uxuxx" }
$version = if ($env:UXUXX_VERSION) { $env:UXUXX_VERSION } else { "latest" }
$arch = [Runtime.InteropServices.RuntimeInformation]::OSArchitecture
if ($arch -ne "X64") { throw "unsupported windows arch: $arch" }

$asset = "uxuxx-x86_64-pc-windows-msvc.zip"
if ($version -eq "latest") {
    $url = "https://github.com/$repo/releases/latest/download/$asset"
} else {
    $url = "https://github.com/$repo/releases/download/$version/$asset"
}

$bin = if ($env:UXUXX_BIN) { $env:UXUXX_BIN } else { Join-Path $env:LOCALAPPDATA "uxuxx\bin" }
New-Item -ItemType Directory -Force -Path $bin | Out-Null
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("uxuxx-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
    Write-Host "installing uxuxx for windows"
    $zip = Join-Path $tmp "uxuxx.zip"
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    $exe = Get-ChildItem -Path $tmp -Filter "uxuxx.exe" -Recurse | Select-Object -First 1
    if (-not $exe) { throw "uxuxx.exe not found in archive" }
    Copy-Item $exe.FullName (Join-Path $bin "uxuxx.exe") -Force

    if ($env:UXUXX_NO_ARTURO -ne "1" -and -not (Get-Command arturo -ErrorAction SilentlyContinue)) {
        Write-Host "installing arturo"
        $art = Join-Path $tmp "arturo.zip"
        try {
            Invoke-WebRequest -Uri "https://github.com/arturo-lang/arturo/releases/download/v0.10.0/arturo-0.10.0-windows-amd64-mini.zip" -OutFile $art -UseBasicParsing
            $adir = Join-Path $tmp "arturo"
            Expand-Archive -Path $art -DestinationPath $adir -Force
            $aexe = Get-ChildItem -Path $adir -Filter "arturo.exe" -Recurse | Select-Object -First 1
            if ($aexe) { Copy-Item $aexe.FullName (Join-Path $bin "arturo.exe") -Force }
        } catch {
            Write-Host "arturo install skipped"
        }
    }

    $old = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $old) { $old = "" }
    if (($old -split ";") -notcontains $bin) {
        [Environment]::SetEnvironmentVariable("Path", "$bin;$old", "User")
        $env:Path = "$bin;$env:Path"
        Write-Host "added $bin to user PATH, restart the terminal"
    }

    & (Join-Path $bin "uxuxx.exe") --version
    Write-Host "installed to $bin"
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
