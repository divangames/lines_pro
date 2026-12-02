$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$errors = New-Object System.Collections.Generic.List[string]
function Query($class) {
    try { @(Get-CimInstance -ClassName $class -ErrorAction Stop) }
    catch { $errors.Add("${class}: $($_.Exception.Message)"); @() }
}
$board = @(Query 'Win32_BaseBoard' | Select-Object Manufacturer,Product,Version,Status)
$bios = @(Query 'Win32_BIOS' | Select-Object Manufacturer,SMBIOSBIOSVersion,SMBIOSMajorVersion,SMBIOSMinorVersion,@{n='ReleaseDate';e={if($_.ReleaseDate){$_.ReleaseDate.ToString('yyyy-MM-dd')}}})
$cpu = @(Query 'Win32_Processor' | Select-Object Name,Manufacturer,Description,SocketDesignation,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed,CurrentClockSpeed,L2CacheSize,L3CacheSize,AddressWidth,Family,Stepping,Revision,VirtualizationFirmwareEnabled)
$gpu = @(Query 'Win32_VideoController' | Select-Object Name,DriverVersion,VideoProcessor,AdapterCompatibility,VideoModeDescription,CurrentRefreshRate,@{n='DriverDate';e={if($_.DriverDate){$_.DriverDate.ToString('yyyy-MM-dd')}}},Status)
$ram = @(Query 'Win32_PhysicalMemory' | Sort-Object DeviceLocator | Select-Object Manufacturer,@{n='PartNumber';e={$_.PartNumber.Trim()}},Capacity,ConfiguredClockSpeed,Speed,SMBIOSMemoryType,ConfiguredVoltage,DeviceLocator,BankLabel,FormFactor,DataWidth,TotalWidth,Attributes,MinVoltage,MaxVoltage)
$arrays = @(Query 'Win32_PhysicalMemoryArray' | Where-Object Use -eq 3 | Select-Object MemoryDevices,MaxCapacityEx,MemoryErrorCorrection)
$computer = @(Query 'Win32_ComputerSystem' | Select-Object Manufacturer,Model,SystemType,TotalPhysicalMemory,NumberOfProcessors,HypervisorPresent)
$disks = @(Query 'Win32_DiskDrive' | Select-Object Model,Size,InterfaceType,FirmwareRevision,MediaType,Partitions,BytesPerSector,Status)
$os = @(Query 'Win32_OperatingSystem' | Select-Object Caption,Version,BuildNumber,OSArchitecture,TotalVisibleMemorySize,FreePhysicalMemory,@{n='LastBootUpTime';e={if($_.LastBootUpTime){$_.LastBootUpTime.ToString('yyyy-MM-dd HH:mm')}}})
$network = @(Query 'Win32_NetworkAdapter' | Where-Object PhysicalAdapter | Select-Object Name,Manufacturer,AdapterType,Speed,NetEnabled,NetConnectionStatus)
$audio = @(Query 'Win32_SoundDevice' | Select-Object Name,Manufacturer,Status)
$monitors = @(Query 'Win32_DesktopMonitor' | Select-Object Name,MonitorManufacturer,MonitorType,ScreenWidth,ScreenHeight,Status)
$batteries = @(Query 'Win32_Battery' | Select-Object Name,Description,BatteryStatus,EstimatedChargeRemaining,DesignVoltage)
$volumes = @(Query 'Win32_LogicalDisk' | Where-Object DriveType -in 2,3 | Select-Object DeviceID,FileSystem,Size,FreeSpace,DriveType)
$signed = @(Query 'Win32_PnPSignedDriver')
$byId = @{}
foreach($d in $signed) { if($d.DeviceID) { $byId[$d.DeviceID] = $d } }
$devices = @(Query 'Win32_PnPEntity' | Where-Object { $_.Present -ne $false } | ForEach-Object {
    $d = $byId[$_.DeviceID]
    [ordered]@{
        name = $(if($_.Name){$_.Name}else{'Неизвестное устройство'})
        class = [string]$_.PNPClass
        manufacturer = [string]$_.Manufacturer
        hardwareIds = @($_.HardwareID | Where-Object {$_})
        compatibleIds = @($_.CompatibleID | Where-Object {$_})
        code = $(if($null -eq $_.ConfigManagerErrorCode){-1}else{[int]$_.ConfigManagerErrorCode})
        version = [string]$d.DriverVersion
        provider = [string]$d.DriverProviderName
        date = $(if($d.DriverDate){$d.DriverDate.ToString('yyyy-MM-dd')}else{''})
        inf = [string]$d.InfName
    }
})
[ordered]@{ schema=1; collectedAt=(Get-Date).ToString('o'); board=$board; bios=$bios; cpu=$cpu; gpu=$gpu; memory=$ram; memoryArrays=$arrays; computer=$computer; disks=$disks; os=$os; network=$network; audio=$audio; monitors=$monitors; batteries=$batteries; volumes=$volumes; devices=$devices; errors=@($errors) } | ConvertTo-Json -Depth 8 -Compress
