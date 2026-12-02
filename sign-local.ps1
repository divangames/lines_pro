param([Parameter(Mandatory=$true)][string]$Executable)
$ErrorActionPreference='Stop'
$record=Join-Path $PSScriptRoot '.local-signing/certificate.json'
if(!(Test-Path -LiteralPath $record)){return}
$info=Get-Content -LiteralPath $record -Raw|ConvertFrom-Json
$cert=Get-Item -LiteralPath ('Cert:/CurrentUser/My/'+$info.thumbprint)
if($cert.Subject -ne 'CN=Divan Games' -or !$cert.HasPrivateKey -or $cert.NotAfter -le (Get-Date)){throw 'Сертификат Divan Games недоступен или истёк.'}
$target=(Resolve-Path -LiteralPath $Executable).Path
$root=(Resolve-Path -LiteralPath $PSScriptRoot).Path.TrimEnd('\')+'\'
if(!$target.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -or [IO.Path]::GetExtension($target) -ne '.exe'){throw 'Подпись разрешена только для EXE этого проекта.'}
$old=Get-AuthenticodeSignature -LiteralPath $target
if($old.SignerCertificate -and $old.SignerCertificate.Thumbprint -ne $cert.Thumbprint){throw 'Файл уже подписан другим сертификатом. Подпись не заменена.'}
$result=Set-AuthenticodeSignature -LiteralPath $target -Certificate $cert -HashAlgorithm SHA256
if($result.Status -ne 'Valid'){throw ('Подпись не подтверждена: '+$result.StatusMessage)}
Write-Host 'Подпись Divan Games проверена.'
