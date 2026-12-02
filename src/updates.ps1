$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $session.ClientApplicationID = 'Linea portable driver inspector'
    $searcher = $session.CreateUpdateSearcher()
    $searcher.Online = $true
    $searcher.ServerSelection = 2
    $result = $searcher.Search("IsInstalled=0 and Type='Driver' and IsHidden=0")
    $updates = @($result.Updates | ForEach-Object {
        [ordered]@{title=[string]$_.Title; hardwareId=[string]$_.DriverHardwareID; manufacturer=[string]$_.DriverManufacturer; model=[string]$_.DriverModel; date=$(if($_.DriverVerDate){$_.DriverVerDate.ToString('yyyy-MM-dd')}else{''}); optional=([bool]$_.BrowseOnly)}
    })
    $warnings = @($result.Warnings | ForEach-Object { [string]$_.Message })
    [ordered]@{ checkedAt=(Get-Date).ToString('o'); source='Windows Update'; resultCode=[int]$result.ResultCode; updates=$updates; warnings=$warnings; error='' } | ConvertTo-Json -Depth 6 -Compress
} catch {
    [ordered]@{ checkedAt=(Get-Date).ToString('o'); source='Windows Update'; resultCode=4; updates=@(); warnings=@(); error=$_.Exception.Message } | ConvertTo-Json -Depth 5 -Compress
}
