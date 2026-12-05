# Build pinned TDLib 1.8.71 (tdjson.dll) with LTO enabled for Windows x64.
[CmdletBinding()]
param(
    [string]$OutDir = "build\tdlib",
    [string]$WorkDir = "build\tdlib-src",
    [string]$VcpkgRoot = $env:VCPKG_INSTALLATION_ROOT,
    [string]$Triplet = "x64-windows-static",
    [int]$Jobs = [Environment]::ProcessorCount
)

$ErrorActionPreference = "Stop"

$TdlibRepo = "https://github.com/tdlib/td.git"
$TdlibCommit = "d18edaa2992e9caf2968d44b5fb8bec52ebd1e66"
$TdlibVersion = "1.8.71"

if (-not $VcpkgRoot -or -not (Test-Path $VcpkgRoot)) {
    if ($env:VCPKG_ROOT -and (Test-Path $env:VCPKG_ROOT)) {
        $VcpkgRoot = $env:VCPKG_ROOT
    } else {
        throw "vcpkg root not found. Pass -VcpkgRoot or set VCPKG_INSTALLATION_ROOT / VCPKG_ROOT."
    }
}

$ToolchainFile = Join-Path $VcpkgRoot "scripts\buildsystems\vcpkg.cmake"
if (-not (Test-Path $ToolchainFile)) {
    throw "vcpkg toolchain file missing at $ToolchainFile"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

$AbsOutDir = (Resolve-Path $OutDir).Path
$AbsWorkDir = (Resolve-Path $WorkDir).Path
$SrcDir = Join-Path $AbsWorkDir "td"
$BuildDir = Join-Path $AbsWorkDir "build-x64"

if (-not (Test-Path (Join-Path $SrcDir ".git"))) {
    git init $SrcDir | Out-Null
    git -C $SrcDir remote add origin $TdlibRepo
}

Write-Host "Fetching pinned TDLib $TdlibVersion ($TdlibCommit)..."
git -C $SrcDir fetch --depth 1 origin $TdlibCommit
git -C $SrcDir checkout --force FETCH_HEAD

$ActualCommit = (git -C $SrcDir rev-parse HEAD).Trim()
if ($ActualCommit -ne $TdlibCommit) {
    throw "TDLib commit mismatch: expected $TdlibCommit, got $ActualCommit"
}

$VcpkgExe = Join-Path $VcpkgRoot "vcpkg.exe"
Write-Host "Installing vcpkg dependencies ($Triplet): gperf, openssl, zlib..."
& $VcpkgExe install "gperf:x64-windows" "openssl:$Triplet" "zlib:$Triplet"
if ($LASTEXITCODE -ne 0) {
    throw "vcpkg dependency installation failed with exit code $LASTEXITCODE"
}

$GperfCandidates = @(
    (Join-Path $VcpkgRoot "installed\x64-windows\tools\gperf\gperf.exe"),
    (Join-Path $VcpkgRoot "installed\$Triplet\tools\gperf\gperf.exe")
)
$GperfExe = $GperfCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $GperfExe) {
    $GperfCmd = Get-Command gperf -ErrorAction SilentlyContinue
    if ($GperfCmd) {
        $GperfExe = $GperfCmd.Source
    }
}
if (-not $GperfExe) {
    throw "Failed to locate gperf.exe after vcpkg install."
}
Write-Host "Using gperf executable: $GperfExe"

$CmakeArgs = @(
    "-S", $SrcDir,
    "-B", $BuildDir,
    "-A", "x64",
    "-DCMAKE_TOOLCHAIN_FILE=$ToolchainFile",
    "-DVCPKG_TARGET_TRIPLET=$Triplet",
    "-DGPERF_EXECUTABLE=$GperfExe",
    "-DCMAKE_BUILD_TYPE=Release",
    "-DTD_ENABLE_LTO=ON",
    "-DTD_ENABLE_DOTNET=OFF",
    "-DTD_ENABLE_JNI=OFF"
)
if ($Triplet -like "*-static") {
    $CmakeArgs += "-DCMAKE_POLICY_DEFAULT_CMP0091=NEW"
    $CmakeArgs += "-DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded`$<`$<CONFIG:Debug>:Debug>"
}

Write-Host "Configuring TDLib with CMake (LTO enabled)..."
& cmake @CmakeArgs
if ($LASTEXITCODE -ne 0) {
    throw "CMake configure failed with exit code $LASTEXITCODE"
}

Write-Host "Building tdjson.dll with $Jobs parallel jobs..."
cmake --build $BuildDir --config Release --target tdjson --parallel $Jobs
if ($LASTEXITCODE -ne 0) {
    throw "CMake build failed with exit code $LASTEXITCODE"
}

$ReleaseDir = Join-Path $BuildDir "Release"
$TdjsonDll = Join-Path $ReleaseDir "tdjson.dll"
if (-not (Test-Path $TdjsonDll)) {
    throw "Failed to locate built tdjson.dll at $TdjsonDll"
}

Copy-Item -Force $TdjsonDll (Join-Path $AbsOutDir "tdjson.dll")

# Copy any non-system companion DLLs (for example when using dynamic vcpkg triplets).
Get-ChildItem -Path $ReleaseDir -Filter "*.dll" | ForEach-Object {
    if ($_.Name -ne "tdjson.dll") {
        Copy-Item -Force $_.FullName (Join-Path $AbsOutDir $_.Name)
    }
}

"$TdlibCommit  $TdlibVersion`n" | Set-Content -NoNewline -Encoding utf8 (Join-Path $AbsOutDir "TDLIB_VERSION.txt")
Write-Host "Built $(Join-Path $AbsOutDir 'tdjson.dll')"
