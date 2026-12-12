# Local, optional ClamAV engine. No service, startup task or system settings.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$parent = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'OmniPack'
$target = Join-Path $parent 'ClamAV-1.5.5'
if (Test-Path -LiteralPath $target) { throw 'The engine directory already exists. Verify its contents before reinstalling.' }
$tmp = Join-Path $parent ([guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    $archive = Join-Path $tmp 'clamav.zip'
    $url = 'https://github.com/Cisco-Talos/clamav/releases/download/clamav-1.5.5/clamav-1.5.5.win.x64.zip'
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $archive
    if ((Get-FileHash -Algorithm SHA256 -LiteralPath $archive).Hash -ne '90169f5e551010bfbd0208b50d9b2fa8988ef396cccbd46b0cc8cae03e22a4a4') {throw 'ClamAV download hash mismatch'}
    $stage = Join-Path $tmp 'checked'
    New-Item -ItemType Directory -Path $stage, "$stage\database" | Out-Null
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        foreach ($entry in $zip.Entries) {
            $relative = $entry.FullName -replace '^clamav-1\.5\.5\.win\.x64/', ''
            if ($relative -notmatch '^([^/]+\.dll|clamscan\.exe|freshclam\.exe|certs/clamav\.crt|COPYING/.+|README\.md)$' -or !$entry.Name) {continue}
            $out = [IO.Path]::GetFullPath((Join-Path $stage $relative))
            if (!$out.StartsWith($stage + '\', [StringComparison]::OrdinalIgnoreCase)) {throw 'Invalid archive path'}
            [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($out)) | Out-Null
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$out)
        }
    } finally { $zip.Dispose() }
    [IO.Directory]::Move($stage,$target)
} finally {
    $resolved = (Resolve-Path -LiteralPath $tmp).Path
    if ($resolved -eq $tmp -and [IO.Path]::GetDirectoryName($resolved) -eq $parent) { Remove-Item -LiteralPath $resolved -Force -Recurse }
}
