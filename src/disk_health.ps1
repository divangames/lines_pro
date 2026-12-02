[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ErrorActionPreference = 'Stop'
function HealthCode($value){switch ([string]$value){'Healthy'{0}'Warning'{1}'Unhealthy'{2}'0'{0}'1'{1}'2'{2}default{$null}}}
function ParseSmart($text,[int]$exitCode){
 try{$value=$text|ConvertFrom-Json -ErrorAction Stop}catch{return @{data=$null;error='smartctl вернул некорректный JSON.'}}
 $detail=@($value.smartctl.messages|ForEach-Object {$_.string})+@($value.smartctl.output|Where-Object {$_ -match 'failed|error|disabled|unavailable|not supported'})
 $errorText=''
 # Exit status is a bit mask: bits 0..2 are command/access failures; higher bits are health/log findings.
 if(($exitCode -band 7) -ne 0){
  $reason=($detail|Select-Object -Unique) -join ' '
  if($reason -match 'Read Device Identity failed.*Input/output error'){$reason='Ошибка ввода-вывода при чтении идентификации накопителя.'}
  elseif($reason -match 'Permission denied|Access is denied|administrator'){$reason='Недостаточно прав для чтения SMART. Запустите мониторинг от администратора.'}
  if(!$reason){$reason='Команда чтения SMART завершилась ошибкой.'}
  $errorText="SMART: $reason (код $exitCode)"
 }
 $hasData=($null -ne $value.smart_status.passed -or $null -ne $value.power_on_time.hours -or $null -ne $value.ata_smart_attributes -or $null -ne $value.nvme_smart_health_information_log -or $null -ne $value.ata_device_statistics)
 if(!$hasData -and !$errorText){$errorText='Накопитель или контроллер не предоставил SMART-счётчики.'}
 return @{data=$(if($hasData){$value}else{$null});error=$errorText}
}
function SmartRead([int]$number){
 if(!(Test-Path -LiteralPath $SmartctlPath)){return @{data=$null;error='smartctl.exe не найден в комплекте приложения.'}}
 $info=New-Object Diagnostics.ProcessStartInfo
 $info.FileName=$SmartctlPath;$info.Arguments='-x --json=o /dev/pd'+$number
 $info.UseShellExecute=$false;$info.CreateNoWindow=$true;$info.RedirectStandardOutput=$true;$info.RedirectStandardError=$true
 $proc=New-Object Diagnostics.Process;$proc.StartInfo=$info
 try{
  $null=$proc.Start();$out=$proc.StandardOutput.ReadToEndAsync();$err=$proc.StandardError.ReadToEndAsync()
  if(!$proc.WaitForExit(8000)){$proc.Kill();$proc.WaitForExit();return @{data=$null;error='SMART: превышено время ожидания ответа (8 с).'}}
  return ParseSmart $out.Result $proc.ExitCode
 }catch{return @{data=$null;error=('Не удалось прочитать SMART: '+$_.Exception.Message)}}finally{$proc.Dispose()}
}
function DeviceStat($smart,$name){$entry=@($smart.ata_device_statistics.pages|ForEach-Object {$_.table}|Where-Object {$_.name -eq $name -and $_.flags.valid})|Select-Object -First 1;if($entry){return $entry.value};return $null}
function UnmappedDisks($rawDisks,$mountedDisks){ foreach($disk in $rawDisks){
 if($mountedDisks.ContainsKey([int]$disk.Index)){continue}
 $size=[uint64]$disk.Size
 $note=if(!$size){'Windows обнаружила устройство, но не получила его ёмкость. Проверьте питание, кабель и порт SATA при выключенном ПК. Причина может быть и в самом накопителе.'}else{'Физический накопитель обнаружен, но доступного тома с буквой нет. Проверьте разделы и состояние подключения в управлении дисками Windows.'}
 [pscustomobject]@{physical=$true;number=[uint32]$disk.Index;path=[string]$disk.DeviceID;model=[string]$disk.Model;size=$size;interface=[string]$disk.InterfaceType;note=$note;checkedAt=(Get-Date).ToString('HH:mm:ss');source='Windows · физические устройства'}
}
}
$volumes=@(Get-CimInstance Win32_LogicalDisk -OperationTimeoutSec 8|Where-Object DriveType -in 2,3)
$physical=@();try{$physical=@(Get-PhysicalDisk)}catch{}
$volumeStatus=@();try{$volumeStatus=@(Get-Volume)}catch{}
$io=@();$eventsAvailable=$false
try{$io=@(Get-WinEvent -FilterHashtable @{LogName='System';ProviderName='disk';Id=7,51,153,157;StartTime=(Get-Date).AddHours(-24)} -MaxEvents 500 -ErrorAction Stop);$eventsAvailable=$true}catch{if($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*'){$eventsAvailable=$true}}
$cache=@{}
$mountedDisks=@{}
$rawDisks=@(Get-CimInstance Win32_DiskDrive -OperationTimeoutSec 8)
$result=foreach($volume in $volumes){
 $row=[ordered]@{path=$volume.DeviceID+'\';name=[string]$volume.VolumeName;model='';health=$null;hours=$null;temperature=$null;wear=$null;readErrors=$null;writeErrors=$null;filesystemHealth=$null;filesystemStatus='';smartPassed=$null;smartError='';criticalWarning=$null;mediaErrors=$null;crcErrors=$null;ioEvents=$null;ioEventIds=@();powerCycles=$null;unsafeShutdowns=$null;readBytes=$null;writtenBytes=$null;checkedAt=(Get-Date).ToString('HH:mm:ss');source='Windows Storage';note='Часть показателей может не поддерживаться накопителем или контроллером.'}
 $letter=$volume.DeviceID.Substring(0,1)
 $vs=$volumeStatus|Where-Object {[string]$_.DriveLetter -eq $letter}|Select-Object -First 1
 if($vs){$row.filesystemHealth=HealthCode $vs.HealthStatus;$row.filesystemStatus=[string]$vs.OperationalStatus}
 try{$parts=@(Get-CimAssociatedInstance -InputObject $volume -Association Win32_LogicalDiskToPartition -OperationTimeoutSec 8);$models=@($parts|ForEach-Object {Get-CimAssociatedInstance -InputObject $_ -Association Win32_DiskDriveToDiskPartition -OperationTimeoutSec 8}|Select-Object -ExpandProperty Model -Unique);$row.model=$models -join ' / '}catch{}
 try{
  $disks=@(Get-Partition -DriveLetter $letter|Get-Disk)
  if($disks.Count -ne 1){$row.note='Том не сопоставлен с одним физическим накопителем.'}else{
   $disk=$disks[0];$mountedDisks[[int]$disk.Number]=$true;$row.health=HealthCode $disk.HealthStatus
   if($eventsAvailable){$number=[string]$disk.Number;$pattern='Harddisk'+[regex]::Escape($number)+'\\|(?:Диск|Disk)\s+'+[regex]::Escape($number)+'(?:\s|\b)';$matchedEvents=@($io|Where-Object {$_.Message -match $pattern});$row.ioEvents=$matchedEvents.Count;$row.ioEventIds=@($matchedEvents|Select-Object -ExpandProperty Id -Unique|Sort-Object)}
   $matched=@($physical|Where-Object {$disk.UniqueId -and $_.UniqueId -eq $disk.UniqueId})
   if($matched.Count -eq 1){try{$counter=$matched[0]|Get-StorageReliabilityCounter;$row.hours=$counter.PowerOnHours;$row.temperature=$counter.Temperature;$row.wear=$counter.Wear;$row.readErrors=$counter.ReadErrorsUncorrected;$row.writeErrors=$counter.WriteErrorsUncorrected}catch{}}
   if(!$cache.ContainsKey([int]$disk.Number)){$cache[[int]$disk.Number]=SmartRead $disk.Number}
   $smartResult=$cache[[int]$disk.Number];$row.smartError=$smartResult.error;$smart=$smartResult.data
   if($smart){
    $row.source='SMART + Windows';if($smart.model_name){$row.model=[string]$smart.model_name};$row.smartPassed=$smart.smart_status.passed
        $hours=$smart.power_on_time.hours;if($null -eq $hours){$hours=DeviceStat $smart 'Power-on Hours'};if($null -ne $hours){$row.hours=$hours}
    if($null -ne $smart.temperature.current){$row.temperature=$smart.temperature.current}
    if($null -ne $smart.endurance_used.current_percent){$row.wear=$smart.endurance_used.current_percent}
    $row.powerCycles=$smart.power_cycle_count
    $nv=$smart.nvme_smart_health_information_log
    $row.criticalWarning=$nv.critical_warning;$row.mediaErrors=$nv.media_errors;$row.unsafeShutdowns=$nv.unsafe_shutdowns
    $row.crcErrors=DeviceStat $smart 'Number of Interface CRC Errors'
    if($null -ne $nv.data_units_read){$row.readBytes=[uint64]$nv.data_units_read*512000;$row.writtenBytes=[uint64]$nv.data_units_written*512000}
    else{$reads=DeviceStat $smart 'Logical Sectors Read';$writes=DeviceStat $smart 'Logical Sectors Written';if($null -ne $reads){$row.readBytes=[uint64]$reads*$smart.logical_block_size};if($null -ne $writes){$row.writtenBytes=[uint64]$writes*$smart.logical_block_size}}
    $row.note='Износ — оценка производителя, а не гарантия исправности. Журнал: 24 часа, до 500 событий Disk; историческая нумерация дисков могла измениться.'
   }
  }
 }catch{}
 [pscustomobject]$row
}
$unmounted=@(UnmappedDisks $rawDisks $mountedDisks)
ConvertTo-Json -InputObject @(@($result)+@($unmounted)|Where-Object {$null -ne $_}) -Depth 6 -Compress
