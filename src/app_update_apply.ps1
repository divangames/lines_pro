param([Parameter(Mandatory=$true)][string]$Archive,[Parameter(Mandatory=$true)][string]$TargetExe,[Parameter(Mandatory=$true)][string]$ExpectedHash,[Parameter(Mandatory=$true)][int]$ParentId,[Parameter(Mandatory=$true)][string]$Version,[Parameter(Mandatory=$true)][string]$Token)
$env:PSModulePath=Join-Path $PSHOME 'Modules'
$ProgressPreference='SilentlyContinue'
$ErrorActionPreference='Stop'
$target=[IO.Path]::GetFullPath($TargetExe)
$root=[IO.Path]::GetDirectoryName($target)
$prefix=$root.TrimEnd('\')+'\'
$stage=Join-Path ([IO.Path]::GetDirectoryName($Archive)) 'payload'
$backup=Join-Path ([IO.Path]::GetDirectoryName($Archive)) 'backup'
$changed=[Collections.Generic.List[object]]::new()
$result=Join-Path $env:LOCALAPPDATA 'Linea/update-result.json'
$work=[IO.Path]::GetDirectoryName($Archive)
$prepared=Join-Path $work 'prepared.json'
$started=Join-Path $env:LOCALAPPDATA ('Linea/update-started-'+$Token+'.json')
$launched=$null
$phase='preparing'
function Save-Result($value){
 $json=$value|ConvertTo-Json -Depth 6
 New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($result)) | Out-Null
 [IO.File]::WriteAllText((Join-Path $work 'result.json'),$json,[Text.UTF8Encoding]::new($false))
 [IO.File]::WriteAllText($result,$json,[Text.UTF8Encoding]::new($false))
}
try {
 if($Token -notmatch '^[a-fA-F0-9]{1,64}$'){throw 'Invalid restart token'}
 if((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -ne $ExpectedHash){throw 'Контрольная сумма пакета не совпадает.'}
 Add-Type -AssemblyName System.IO.Compression.FileSystem
 $zip=[IO.Compression.ZipFile]::OpenRead($Archive)
 try {
  foreach($entry in $zip.Entries){
   $name=$entry.FullName.Replace('\','/')
   if($name.StartsWith('/') -or $name.Contains(':') -or @($name.Split('/')|Where-Object {$_ -eq '..'}).Count){throw 'Недопустимый путь в архиве.'}
  }
 } finally {$zip.Dispose()}
 [IO.Compression.ZipFile]::ExtractToDirectory($Archive,$stage)
 $payload=Join-Path $stage 'Линия'
 if(!(Test-Path -LiteralPath (Join-Path $payload 'Линия.exe'))){throw 'В архиве отсутствует Линия/Линия.exe.'}
 $files=@(Get-ChildItem -LiteralPath $payload -File -Recurse | Sort-Object @{Expression={if($_.Name -eq 'Линия.exe'){0}else{1}}},FullName)
 $plan=@(foreach($file in $files){
  $relative=$file.FullName.Substring($payload.Length+1)
  if($relative -ne 'Линия.exe' -and $relative -ne 'README.md' -and !$relative.StartsWith('tools\') -and !$relative.StartsWith('licenses\')){throw "Непредусмотренный файл пакета: $relative"}
  $dest=if($relative -eq 'Линия.exe'){$target}else{[IO.Path]::GetFullPath((Join-Path $root $relative))}
  if(!$dest.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){throw 'Путь обновления выходит за папку приложения.'}
  # Refuse existing junction/symlink parents so archive files cannot escape through a local reparse point.
  $parent=[IO.Path]::GetDirectoryName($dest)
  while($parent -and $parent.Length -ge $root.Length){
   if((Test-Path -LiteralPath $parent) -and ((Get-Item -LiteralPath $parent).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Папка обновления содержит ссылку. Обновите копию вручную.'}
   $parent=[IO.Path]::GetDirectoryName($parent)
  }
  if((Test-Path -LiteralPath $dest) -and ((Get-Item -LiteralPath $dest).Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Целевой файл является ссылкой.'}
  [pscustomobject]@{source=$file.FullName;dest=$dest;backup=(Join-Path $backup $relative);existed=(Test-Path -LiteralPath $dest)}
 })
 [IO.File]::WriteAllText($prepared,'{"ready":true}',[Text.UTF8Encoding]::new($false))
 $phase='waiting_for_exit'
 $process=Get-Process -Id $ParentId -ErrorAction SilentlyContinue
 if($process -and !$process.WaitForExit(60000)){throw 'Приложение не завершилось за 60 секунд.'}
 $phase='installing'
 foreach($item in $plan){
  if($item.existed){New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($item.backup)) | Out-Null;Copy-Item -LiteralPath $item.dest -Destination $item.backup -Force}
  $changed.Add($item)
  New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($item.dest)) | Out-Null
  Copy-Item -LiteralPath $item.source -Destination $item.dest -Force
 }
 $phase='restarting'
 $launched=Start-Process -FilePath $target -ArgumentList @('--updated',$Token) -WorkingDirectory $root -PassThru
 $deadline=(Get-Date).AddSeconds(30)
 $ack=$null
 while((Get-Date) -lt $deadline){
  if(Test-Path -LiteralPath $started){try{$candidate=Get-Content -LiteralPath $started -Encoding UTF8 -Raw|ConvertFrom-Json;if($candidate.version -eq $Version -and $candidate.pid -eq $launched.Id -and $candidate.exe -eq $target){$ack=$candidate;break}}catch{}}
  $launched.Refresh()
  if($launched.HasExited){throw 'Новая программа завершилась до подтверждения запуска.'}
  Start-Sleep -Milliseconds 200
 }
 if(!$ack){throw 'Новая программа не подтвердила запуск за 30 секунд.'}
 Save-Result @{success=$true;phase='complete';version=$Version;message='Линия обновлена и перезапущена.';backup=$backup;previousPid=$ParentId;pid=$launched.Id;exe=$target}
} catch {
 $message=$_.Exception.Message
 if($launched){try{if(!$launched.HasExited){$launched.Kill();$launched.WaitForExit(5000)|Out-Null}}catch{$message+=' Не удалось завершить неответивший новый процесс.'}}
 for($i=$changed.Count-1;$i -ge 0;$i--){$item=$changed[$i];try{if($item.existed){Copy-Item -LiteralPath $item.backup -Destination $item.dest -Force}else{if(Test-Path -LiteralPath $item.dest){Remove-Item -LiteralPath $item.dest -Force}}}catch{$message+=' Не удалось восстановить: '+$item.dest}}
 Save-Result @{success=$false;phase=$phase;version=$Version;message=$message;backup=$backup;modifiedFiles=$changed.Count;previousPid=$ParentId}
 $parent=Get-Process -Id $ParentId -ErrorAction SilentlyContinue
 if($parent){$null=$parent.WaitForExit(5000)}
 if(!(Get-Process -Id $ParentId -ErrorAction SilentlyContinue)){Start-Process -FilePath $target -ArgumentList '--update-recovery' -WorkingDirectory $root}
 exit 1
}
