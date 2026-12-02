$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$sections=New-Object System.Collections.Generic.List[object]
function Text($v){if($null -eq $v){return 'Не сообщено'};if($v -is [bool]){if($v){return 'Да'}else{return 'Нет'}};if($v -is [datetime]){return $v.ToString('yyyy-MM-dd HH:mm:ss')};if($v -is [array]){return ($v -join ', ')};if([string]::IsNullOrWhiteSpace([string]$v)){return 'Не сообщено'};return [string]$v}
function Item($name,$data,$fields){
    $rows=New-Object System.Collections.Generic.List[object]
    foreach($key in $fields.Keys){$rows.Add([string[]]@([string]$fields[$key],(Text $data.$key)))}
    [ordered]@{name=(Text $name);rows=@($rows.ToArray())}
}
function Section($name,$source,[scriptblock]$body){
    $errorText='';$entries=@()
    try{$entries=@(& $body)}catch{$errorText=$_.Exception.Message}
    $sections.Add([ordered]@{name=$name;source=$source;error=$errorText;entries=$entries})
}
function Cim($class,$namespace='root/cimv2'){Get-CimInstance -Namespace $namespace -ClassName $class -OperationTimeoutSec 5 -ErrorAction Stop}
function Decode($bytes){-join @($bytes|Where-Object {$_ -ne 0}|ForEach-Object {[char]$_})}
Section 'Мониторы · EDID' 'Windows root/wmi · EDID' {
    $params=@(Cim 'WmiMonitorBasicDisplayParams' 'root/wmi')
    foreach($m in @(Cim 'WmiMonitorID' 'root/wmi')){
        $p=$params|Where-Object InstanceName -eq $m.InstanceName|Select-Object -First 1
        $name=Decode $m.UserFriendlyName
        if(!$name){$name='Монитор '+(Decode $m.ProductCodeID)}
        $data=[pscustomobject]@{Vendor=(Decode $m.ManufacturerName);Product=(Decode $m.ProductCodeID);Year=$m.YearOfManufacture;Week=$m.WeekOfManufacture;Active=$m.Active;Width=$p.MaxHorizontalImageSize;Height=$p.MaxVerticalImageSize;Input=$(if($null -eq $p){'Не сообщено'}elseif($p.VideoInputType -eq 1){'Цифровой'}else{'Аналоговый'});Diagonal=$(if($p.MaxHorizontalImageSize -gt 0 -and $p.MaxVerticalImageSize -gt 0){[math]::Round([math]::Sqrt([math]::Pow($p.MaxHorizontalImageSize,2)+[math]::Pow($p.MaxVerticalImageSize,2))/2.54,1)}else{'Не сообщено'})}
        Item $name $data ([ordered]@{Vendor='Код производителя';Product='Код модели';Year='Год выпуска';Week='Неделя выпуска';Active='Активен';Width='Ширина изображения, см';Height='Высота изображения, см';Diagonal='Диагональ по EDID, дюймы';Input='Тип сигнала'})
    }
}
Section 'Слоты расширения' 'Win32_SystemSlot · SMBIOS' {foreach($v in @(Cim 'Win32_SystemSlot')){Item $v.SlotDesignation $v ([ordered]@{SlotDesignation='Обозначение';Description='Описание';CurrentUsage='Использование, код SMBIOS';MaxDataWidth='Макс. ширина данных';Shared='Общий слот';Status='Состояние'})}}
Section 'Кэш · SMBIOS' 'Win32_CacheMemory' {foreach($v in @(Cim 'Win32_CacheMemory')){Item $v.Name $v ([ordered]@{Purpose='Назначение';InstalledSize='Установлено, КиБ';MaxCacheSize='Максимум, КиБ';Level='Уровень, код WMI';Associativity='Ассоциативность, код WMI';ErrorCorrectType='Коррекция ошибок, код WMI'})}}
Section 'Разделы накопителей' 'Win32_DiskPartition' {foreach($v in @(Cim 'Win32_DiskPartition')){Item $v.Name $v ([ordered]@{DiskIndex='Индекс физического диска';Index='Индекс раздела';Type='Тип';Size='Размер, байт';StartingOffset='Смещение, байт';BootPartition='Загрузочный';PrimaryPartition='Основной';BlockSize='Блок, байт'})}}
Section 'Контроллеры хранения' 'Win32_SCSIController / Win32_IDEController' {foreach($class in @('Win32_SCSIController','Win32_IDEController')){foreach($v in @(Cim $class)){Item $v.Name $v ([ordered]@{Manufacturer='Производитель';Description='Описание';Status='Состояние';ProtocolSupported='Протокол, код WMI'})}}}
Section 'USB-контроллеры' 'Win32_USBController' {foreach($v in @(Cim 'Win32_USBController')){Item $v.Name $v ([ordered]@{Manufacturer='Производитель';Description='Описание';Status='Состояние';ProtocolSupported='Протокол, код WMI'})}}
Section 'Клавиатуры и указатели' 'Win32_Keyboard / Win32_PointingDevice' {
    foreach($v in @(Cim 'Win32_Keyboard')){Item $v.Name $v ([ordered]@{Description='Описание';NumberOfFunctionKeys='Функциональных клавиш';Status='Состояние'})}
    foreach($v in @(Cim 'Win32_PointingDevice')){Item $v.Name $v ([ordered]@{Manufacturer='Производитель';NumberOfButtons='Кнопок';PointingType='Тип указателя, код WMI';Status='Состояние'})}
}
Section 'Принтеры' 'Win32_Printer · без сетевых адресов' {foreach($v in @(Cim 'Win32_Printer')){Item $v.DriverName $v ([ordered]@{DriverName='Драйвер';Default='По умолчанию';Local='Локальный';Network='Сетевой';WorkOffline='Автономный режим';PrinterStatus='Состояние, код WMI'})}}
Section 'Службы Windows' 'Win32_Service · снимок' {foreach($v in @(Cim 'Win32_Service'|Sort-Object DisplayName)){Item $v.DisplayName $v ([ordered]@{Name='Системное имя';State='Состояние';StartMode='Тип запуска';Started='Запущена';ProcessId='PID';ServiceType='Тип';ExitCode='Код завершения'})}}
Section 'Системные драйверы' 'Win32_SystemDriver · снимок' {foreach($v in @(Cim 'Win32_SystemDriver'|Sort-Object DisplayName)){Item $v.DisplayName $v ([ordered]@{Name='Системное имя';State='Состояние';StartMode='Тип запуска';ServiceType='Тип';Started='Запущен';ErrorControl='Обработка ошибок'})}}
Section 'Процессы' 'Win32_Process · без командных строк и пользователей' {foreach($v in @(Cim 'Win32_Process'|Sort-Object Name,ProcessId)){Item ($v.Name+' · PID '+$v.ProcessId) $v ([ordered]@{Name='Имя';ProcessId='PID';ParentProcessId='Родительский PID';ThreadCount='Потоков';HandleCount='Дескрипторов';WorkingSetSize='Рабочий набор, байт';VirtualSize='Виртуальная память, байт';CreationDate='Время запуска'})}}
Section 'Установленные программы' 'Uninstall registry · HKLM x64/x86 и HKCU · без Win32_Product' {
    $apps=New-Object System.Collections.Generic.List[object]
    foreach($scope in @(@('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall','Компьютер x64'),@('HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall','Компьютер x86'),@('HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall','Текущий пользователь'))){
        if(Test-Path -LiteralPath $scope[0]){foreach($key in @(Get-ChildItem -LiteralPath $scope[0])){$v=Get-ItemProperty -LiteralPath $key.PSPath;if($v.DisplayName -and $v.SystemComponent -ne 1){$apps.Add([pscustomobject]@{DisplayName=$v.DisplayName;DisplayVersion=$v.DisplayVersion;Publisher=$v.Publisher;InstallDate=$v.InstallDate;EstimatedSize=$v.EstimatedSize;Scope=$scope[1]})}}}
    }
    foreach($v in @($apps|Sort-Object DisplayName,DisplayVersion,Scope -Unique)){Item $v.DisplayName $v ([ordered]@{DisplayVersion='Версия';Publisher='Издатель';InstallDate='Дата установки, данные реестра';EstimatedSize='Размер по реестру, КиБ';Scope='Область установки'})}
}
Section 'Приложения Microsoft Store' 'Get-AppxPackage · текущий пользователь' {foreach($v in @(Get-AppxPackage -ErrorAction Stop|Where-Object {-not $_.IsFramework -and -not $_.IsResourcePackage}|Sort-Object Name)){Item $v.Name $v ([ordered]@{Version='Версия';Architecture='Архитектура';SignatureKind='Тип подписи';Status='Состояние';NonRemovable='Неудаляемый системный пакет'})}}
Section 'Автозагрузка · реестр' 'Run / RunOnce · только названия записей' {
    foreach($hive in @('HKLM:','HKCU:')){foreach($part in @('Run','RunOnce')){$path="$hive\SOFTWARE\Microsoft\Windows\CurrentVersion\$part";if(Test-Path -LiteralPath $path){$key=Get-Item -LiteralPath $path;foreach($name in $key.GetValueNames()){Item $name ([pscustomobject]@{Scope=$(if($hive -eq 'HKLM:'){'Компьютер'}else{'Текущий пользователь'});Kind=$part;Note='Наличие записи не подтверждает разрешение запуска в диспетчере задач'}) ([ordered]@{Scope='Область';Kind='Раздел';Note='Примечание'})}}}}
}
Section 'Обновления Windows · QFE' 'Win32_QuickFixEngineering · не полная история Windows Update' {foreach($v in @(Cim 'Win32_QuickFixEngineering'|Sort-Object HotFixID)){Item $v.HotFixID $v ([ordered]@{Description='Тип';InstalledOn='Установлено';Caption='Справка'})}}
Section 'Переменные среды · система' 'Windows · только безопасные значения' {
    foreach($name in @('OS','PROCESSOR_ARCHITECTURE','PROCESSOR_IDENTIFIER','NUMBER_OF_PROCESSORS')){Item $name ([pscustomobject]@{Value=[Environment]::GetEnvironmentVariable($name)}) ([ordered]@{Value='Значение'})}
}
Section 'Защита · Microsoft Defender' 'Get-MpComputerStatus' {$v=Get-MpComputerStatus -ErrorAction Stop;Item 'Microsoft Defender' $v ([ordered]@{AMServiceEnabled='Служба защиты';AntivirusEnabled='Антивирус';RealTimeProtectionEnabled='Защита в реальном времени';BehaviorMonitorEnabled='Мониторинг поведения';IoavProtectionEnabled='Проверка загрузок';NISEnabled='Защита сети';AntivirusSignatureVersion='Версия сигнатур';AntivirusSignatureLastUpdated='Обновление сигнатур';QuickScanEndTime='Последнее быстрое сканирование';FullScanEndTime='Последнее полное сканирование'})}
Section 'Защита · TPM' 'Get-Tpm · только чтение' {$v=Get-Tpm -ErrorAction Stop;Item 'Trusted Platform Module' $v ([ordered]@{TpmPresent='Обнаружен';TpmReady='Готов';TpmEnabled='Включён';TpmActivated='Активирован';ManufacturerIdTxt='Производитель';ManufacturerVersion='Версия';LockedOut='Заблокирован'})}
Section 'Защита · Secure Boot' 'Confirm-SecureBootUEFI · только чтение' {$v=[pscustomobject]@{Enabled=Confirm-SecureBootUEFI -ErrorAction Stop};Item 'Secure Boot' $v ([ordered]@{Enabled='Включён'})}
Section 'Защита · брандмауэр' 'Get-NetFirewallProfile · ActiveStore' {foreach($v in @(Get-NetFirewallProfile -PolicyStore ActiveStore -ErrorAction Stop)){Item $v.Name $v ([ordered]@{Enabled='Включён';DefaultInboundAction='Входящие по умолчанию';DefaultOutboundAction='Исходящие по умолчанию';NotifyOnListen='Уведомления'})}}
Section 'Сетевые интерфейсы · параметры' 'Get-NetAdapter · без IP и MAC' {foreach($v in @(Get-NetAdapter -ErrorAction Stop)){Item $v.InterfaceDescription $v ([ordered]@{Status='Состояние';LinkSpeed='Скорость соединения';MediaType='Тип среды';PhysicalMediaType='Физическая среда';DriverVersion='Версия драйвера';DriverDate='Дата драйвера';DriverProvider='Поставщик драйвера';MtuSize='MTU'})}}
ConvertTo-Json -InputObject @($sections.ToArray()) -Depth 10 -Compress
