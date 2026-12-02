param([Parameter(Mandatory=$true)][string]$Archive,[Parameter(Mandatory=$true)][string]$TargetExe,[Parameter(Mandatory=$true)][string]$ExpectedHash,[Parameter(Mandatory=$true)][int]$ParentId)
$ErrorActionPreference='Stop'
$target=[IO.Path]::GetFullPath($TargetExe)
$root=[IO.Path]::GetDirectoryName($target)
$prefix=$root.TrimEnd('\')+'\'
$stage=Join-Path ([IO.Path]::GetDirectoryName($Archive)) 'payload'
$backup=Join-Path ([IO.Path]::GetDirectoryName($Archive)) 'backup'
$changed=[Collections.Generic.List[object]]::new()
$result=Join-Path $env:LOCALAPPDATA 'Linea/update-result.json'
try {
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
 $process=Get-Process -Id $ParentId -ErrorAction SilentlyContinue
 if($process -and !$process.WaitForExit(60000)){throw 'Приложение не завершилось за 60 секунд.'}
 foreach($item in $plan){
  if($item.existed){New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($item.backup)) | Out-Null;Copy-Item -LiteralPath $item.dest -Destination $item.backup -Force}
  $changed.Add($item)
  New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($item.dest)) | Out-Null
  Copy-Item -LiteralPath $item.source -Destination $item.dest -Force
 }
 New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($result)) | Out-Null
 @{success=$true;message='Линия обновлена. Резервная копия сохранена рядом с загруженным пакетом.';backup=$backup}|ConvertTo-Json|Set-Content -LiteralPath $result -Encoding UTF8
 Start-Process -FilePath $target -WindowStyle Hidden
} catch {
 $message=$_.Exception.Message
 for($i=$changed.Count-1;$i -ge 0;$i--){$item=$changed[$i];try{if($item.existed){Copy-Item -LiteralPath $item.backup -Destination $item.dest -Force}else{if(Test-Path -LiteralPath $item.dest){Remove-Item -LiteralPath $item.dest -Force}}}catch{$message+=' Не удалось восстановить: '+$item.dest}}
 New-Item -ItemType Directory -Force -Path ([IO.Path]::GetDirectoryName($result)) | Out-Null
 @{success=$false;message=$message;backup=$backup;modifiedFiles=$changed.Count}|ConvertTo-Json|Set-Content -LiteralPath $result -Encoding UTF8
 $parent=Get-Process -Id $ParentId -ErrorAction SilentlyContinue
 if($parent){$null=$parent.WaitForExit(5000)}
 if(!(Get-Process -Id $ParentId -ErrorAction SilentlyContinue)){Start-Process -FilePath $target -ArgumentList '--update-recovery' -WindowStyle Hidden}
 exit 1
}
