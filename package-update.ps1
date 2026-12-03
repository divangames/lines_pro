param([string]$DistributionPath='dist/Линия')
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$version=([regex]::Match((Get-Content (Join-Path $root 'Cargo.toml') -Raw),'(?m)^version = "([^"]+)"')).Groups[1].Value
$stage=Join-Path $env:TEMP ('linea-release-'+[guid]::NewGuid().ToString('N'))
$payload=Join-Path $stage 'Линия'
New-Item -ItemType Directory -Force -Path $payload | Out-Null
foreach($name in @('Линия.exe','README.md','licenses','tools')){Copy-Item -LiteralPath (Join-Path (Join-Path $root $DistributionPath) $name) -Destination $payload -Recurse -Force}
$out=Join-Path $root "dist/Linea-$version-x64.zip"
Compress-Archive -LiteralPath $payload -DestinationPath $out -Force
@{version=$version;file=[IO.Path]::GetFileName($out);sha256=(Get-FileHash -LiteralPath $out -Algorithm SHA256).Hash}|ConvertTo-Json|Set-Content -LiteralPath ($out+'.json') -Encoding UTF8
Write-Output $out
