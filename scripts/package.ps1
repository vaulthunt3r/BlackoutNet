param([ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version='0.4.25',[string]$BinaryDirectory,[string]$DistributionRoot)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
if(!$BinaryDirectory){$BinaryDirectory=Join-Path $root 'target/release'}
if(!$DistributionRoot){$DistributionRoot=Join-Path $root 'dist'}
$BinaryDirectory=[IO.Path]::GetFullPath($BinaryDirectory,$root)
$DistributionRoot=[IO.Path]::GetFullPath($DistributionRoot,$root)
$destination=Join-Path $DistributionRoot ('BlackoutNet-'+$Version)
$release=Join-Path $DistributionRoot ('release-'+$Version)
New-Item -ItemType Directory -Force -Path $destination,$release | Out-Null
Copy-Item -LiteralPath (Join-Path $BinaryDirectory 'blackoutnet.exe') -Destination (Join-Path $destination 'BlackoutNet.exe')
# GNU Windows builds import the WebView2 loader DLL at process startup, including
# native diagnostic/engine modes. Keep the signed x64 loader beside the exe.
$loader=Join-Path $BinaryDirectory 'WebView2Loader.dll'
if(Test-Path -LiteralPath $loader){Copy-Item -LiteralPath $loader -Destination (Join-Path $destination 'WebView2Loader.dll')}
Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $destination 'LICENSE')
Copy-Item -LiteralPath (Join-Path $root ('docs\release-'+$Version+'.md')) -Destination (Join-Path $destination 'README.md')
New-Item -ItemType Directory -Force -Path (Join-Path $destination 'licenses') | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'licenses\react-bits.txt') -Destination (Join-Path $destination 'licenses\react-bits.txt')
Copy-Item -LiteralPath (Join-Path $root 'licenses\third-party.txt') -Destination (Join-Path $destination 'licenses\third-party.txt')
Copy-Item -LiteralPath (Join-Path $root 'licenses\silkscreen-OFL.txt') -Destination (Join-Path $destination 'licenses\silkscreen-OFL.txt')
Copy-Item -LiteralPath (Join-Path $root 'licenses\nsis.txt') -Destination (Join-Path $destination 'licenses\nsis.txt')
Set-Content -LiteralPath (Join-Path $destination 'portable.mode') -Value "BlackoutNet portable $Version" -Encoding utf8
# Package only application files: never include user data, protected passwords or logs.
$files=@('BlackoutNet.exe','LICENSE','README.md','portable.mode','licenses/react-bits.txt','licenses/third-party.txt','licenses/silkscreen-OFL.txt','licenses/nsis.txt')
if(Test-Path -LiteralPath $loader){$files+='WebView2Loader.dll'}
$zipPath=Join-Path $release ('BlackoutNet-'+$Version+'-Portable-x64.zip')
if(Test-Path -LiteralPath $zipPath){Remove-Item -LiteralPath $zipPath}
$zip=[IO.Compression.ZipFile]::Open($zipPath,[IO.Compression.ZipArchiveMode]::Create)
try {foreach($file in $files){[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Join-Path $destination $file),$file,[IO.Compression.CompressionLevel]::Optimal) | Out-Null}} finally {$zip.Dispose()}
$archive=[IO.Compression.ZipFile]::OpenRead($zipPath)
try {
 $entries=@($archive.Entries.FullName)
 if(@(Compare-Object $entries $files).Count){throw 'Portable archive does not match the public file whitelist.'}
 foreach ($required in @('BlackoutNet.exe','LICENSE','README.md')) {if ($required -notin $entries) {throw "Missing release file: $required"}}
 if (@($entries | Where-Object {$_ -match '(^|[/\\])data[/\\]'}).Count -gt 0) {throw 'User data must never enter the release archive'}
} finally {$archive.Dispose()}
Get-FileHash -LiteralPath (Join-Path $destination 'BlackoutNet.exe') -Algorithm SHA256 | Select-Object Path,Hash
