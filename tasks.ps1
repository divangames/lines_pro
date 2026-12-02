param([ValidateSet('Run','Build','Msi','Status')][string]$Action='Run')
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$exe=Join-Path $PSScriptRoot 'dist\Линия\Линия.exe'
$manifest=Join-Path $PSScriptRoot 'dist\build-manifest.json'
function Fingerprint {
    $files=@(Get-ChildItem src,assets -Recurse -File | Where-Object Extension -in '.rs','.ps1','.ttf','.txt','.exe','.h','.gz')
    $files+=Get-Item Cargo.toml,Cargo.lock,build.ps1,README.md
    $lines=@($files | Sort-Object FullName | ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length) + ':' + (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash })
    $sha=[System.Security.Cryptography.SHA256]::Create()
    try { ([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes(($lines -join "`n"))))).Replace('-','') } finally {$sha.Dispose()}
}
function IsCurrent {
    if(!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $manifest)){return $false}
    try{$m=Get-Content -LiteralPath $manifest -Raw -Encoding UTF8 | ConvertFrom-Json; return $m.source -eq (Fingerprint) -and $m.binary -eq (Get-FileHash -LiteralPath $exe).Hash}catch{return $false}
}
function Build {
    & "$PSScriptRoot\build.ps1"
    if($LASTEXITCODE -ne 0){throw 'Сборка не завершена'}
    @{source=(Fingerprint);binary=(Get-FileHash -LiteralPath $exe).Hash;builtAt=(Get-Date).ToString('o')} | ConvertTo-Json | Set-Content -LiteralPath $manifest -Encoding UTF8
}
try {
    if($Action -eq 'Status'){[pscustomobject]@{Current=(IsCurrent);Executable=$exe}|ConvertTo-Json;exit 0}
    if($Action -eq 'Build'){Build;Write-Host "Portable готов: $exe";exit 0}
    if(IsCurrent){Write-Host 'Актуальная готовая сборка найдена; пересборка не нужна.'}else{Write-Host 'Актуальной сборки нет. Собираем…';Build}
    if($Action -eq 'Run'){Start-Process -FilePath $exe;exit 0}
    & "$PSScriptRoot\package-msi.ps1"
    if($LASTEXITCODE -ne 0){throw 'Упаковка не завершена'}
} catch {Write-Host $_ -ForegroundColor Red;exit 1}

