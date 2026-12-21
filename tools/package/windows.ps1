# Makes a folder of Blit and one of Blitfin on Windows and a zip of each, with libmpv inside.
#
# Run from the repository root, on Windows:
#
#     powershell -ExecutionPolicy Bypass -File tools\package\windows.ps1 -Mpv <folder> [-Only blit|blitfin] [-DebugBuild]
#
# -Mpv is the folder the mpv project's own libmpv for Windows was unpacked into
# (libmpv-...-x86_64-w64-mingw32-gpl.zip, docs/building.md): libmpv-2.dll and, beside it,
# its licence and the list of what it was built of, which go along.
#
# What comes out is under target\package\. Nothing is installed and nothing is signed: a
# folder to put anywhere and start the program from, which Windows asks about the first
# time. -DebugBuild takes the debug build, which is there sooner. docs/decisions/0060 says
# what is still missing for something to hand out.
param(
    [string]$Mpv,
    [string]$Only,
    [switch]$DebugBuild
)
$ErrorActionPreference = 'Stop'

# The programs by their cargo package.
$titles = [ordered]@{ blit = 'Blit'; blitfin = 'Blitfin' }
$crates = @($titles.Keys)
if ($Only) {
    if (-not $titles.Contains($Only)) { throw "-Only takes blit or blitfin, not '$Only'" }
    $crates = @($Only)
}
if (-not $Mpv) { throw '-Mpv <folder>: where libmpv-2.dll and its LICENSE.GPL are' }
$library = Join-Path $Mpv 'libmpv-2.dll'
$licence = Join-Path $Mpv 'LICENSE.GPL'
foreach ($needed in $library, $licence) {
    if (-not (Test-Path $needed)) { throw "$needed is not there: -Mpv takes the whole of what mpv's package holds" }
}
$details = Join-Path $Mpv 'build-details.md'

$kind = 'release'
$build = @('build', '--release')
if ($DebugBuild) {
    $kind = 'debug'
    $build = @('build')
}
foreach ($crate in $crates) { $build += @('-p', $crate) }
& cargo @build
if ($LASTEXITCODE -ne 0) { throw "cargo $build failed" }
$known = (& cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages

$out = Join-Path 'target' 'package'
foreach ($crate in $crates) {
    $title = $titles[$crate]
    $version = ($known | Where-Object { $_.name -eq $crate }).version
    $stage = Join-Path $out $title
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
    New-Item -ItemType Directory -Force -Path $stage | Out-Null

    Copy-Item (Join-Path "target\$kind" "$crate.exe") (Join-Path $stage "$title.exe")
    Copy-Item $library $stage
    Copy-Item 'LICENSE' (Join-Path $stage 'LICENSE.txt')
    Copy-Item $licence (Join-Path $stage 'mpv-LICENSE.GPL.txt')
    $said = @(
        "$title $version is under the GNU General Public License, version 3 or later",
        '(LICENSE.txt).',
        '',
        "It comes with libmpv-2.dll, the mpv project's own build of mpv for Windows",
        "(https://mpv.io), version $((Get-Item $library).VersionInfo.ProductVersion), with FFmpeg and the other",
        'libraries it plays with inside, under the GNU General Public License:',
        'mpv-LICENSE.GPL.txt is the licence its package comes with.'
    )
    if (Test-Path $details) {
        Copy-Item $details (Join-Path $stage 'mpv-build-details.md')
        $said += 'mpv-build-details.md names what it was built of, each part by where its source is.'
    }
    Set-Content -Path (Join-Path $stage 'LIBRARIES.txt') -Value $said -Encoding ASCII

    # The folder itself goes into the zip, for whoever unpacks it to get one folder.
    $zip = Join-Path $out "$title-$version-windows-x64.zip"
    if (Test-Path $zip) { Remove-Item -Force $zip }
    Compress-Archive -Path $stage -DestinationPath $zip
    "{0}: {1:N1} MB" -f $zip, ((Get-Item $zip).Length / 1MB)
}
