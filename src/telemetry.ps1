$ErrorActionPreference='Stop'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
$errors=@();$cpu=@();$gpu=@();$memory=$null
try{$os=Get-CimInstance Win32_OperatingSystem;$memory=[ordered]@{totalBytes=([uint64]$os.TotalVisibleMemorySize*1024);availableBytes=([uint64]$os.FreePhysicalMemory*1024)}}catch{$errors+='Память: '+$_.Exception.Message}
try{$cpu=@(Get-CimInstance Win32_PerfFormattedData_Counters_ProcessorInformation | Select-Object Name,PercentProcessorTime,ProcessorFrequency,PercentofMaximumFrequency)}catch{$errors+='Датчики ЦПУ: '+$_.Exception.Message}
# GPU sensors are collected natively in Rust.
$monitoring=@();$electrical=@();$psus=@();$plan='';$batteries=@()
try{$text=(& "$env:SystemRoot\System32\powercfg.exe" /getactivescheme) -join ' ';if($text -match '\((.*)\)'){$plan=$Matches[1]}}catch{}
try{$batteries=@(Get-CimInstance Win32_Battery -OperationTimeoutSec 2 | Select-Object Name,EstimatedChargeRemaining,DesignVoltage,BatteryStatus)}catch{}
# Read existing monitoring providers only. Do not install or load a kernel driver.
foreach($ns in @('root/LibreHardwareMonitor','root/OpenHardwareMonitor')){
    try{
        $hardware=@(Get-CimInstance -Namespace $ns -ClassName Hardware -OperationTimeoutSec 2 -ErrorAction Stop)
        $readings=@(Get-CimInstance -Namespace $ns -ClassName Sensor -OperationTimeoutSec 2 -ErrorAction Stop)
        foreach($sensor in $readings){if($null -ne $sensor.Value){$parent=$hardware | Where-Object Identifier -eq $sensor.Parent | Select-Object -First 1;$monitoring+=@{name=$sensor.Name;device=$parent.Name;kind=$sensor.SensorType;value=$sensor.Value;source=$ns;id=$sensor.Identifier}};if($sensor.SensorType -in 'Voltage','Power','Current' -and $null -ne $sensor.Value){$parent=$hardware | Where-Object Identifier -eq $sensor.Parent | Select-Object -First 1;$electrical+=@{name=$sensor.Name;device=$parent.Name;kind=$sensor.SensorType;value=$sensor.Value;source=$ns;id=$sensor.Identifier}}}
        $psus=@($hardware | Where-Object {$_.HardwareType -eq 'Psu' -and $_.Name -and $_.Name -notmatch '^(PSU|Power Supply|Unknown|Default string)$'} | Select-Object -ExpandProperty Name)
        break
    }catch{}
}
[ordered]@{at=(Get-Date).ToString('HH:mm:ss');cpu=$cpu;gpu=$gpu;memory=$memory;errors=$errors;monitoring=$monitoring;electrical=$electrical;power_plan=$plan;batteries=$batteries;psus=$psus}|ConvertTo-Json -Depth 5 -Compress
