$ErrorActionPreference='Stop'
# Load only the pure parsing functions; do not enumerate or access disks.
$source=[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'src/disk_health.ps1'))
$definitions=$source.Substring(0,$source.IndexOf('$volumes=@('))
. ([scriptblock]::Create($definitions))
function Check($condition,$message){if(!$condition){throw $message}}
$r=ParseSmart '{"smartctl":{"output":["Read Device Identity failed: Input/output error"]}}' 2
Check ($null -eq $r.data) 'Identity error must not be accepted as SMART data'
Check ($r.error -match 'ввода-вывода') 'Actual I/O reason must be visible'
$r=ParseSmart '{"power_on_time":{"hours":5137},"smartctl":{}}' 4
Check ($r.data.power_on_time.hours -eq 5137) 'Partial data must retain hours without smart_status'
Check (![string]::IsNullOrEmpty($r.error)) 'Partial command failure must remain visible'
$r=ParseSmart '{"smart_status":{"passed":false},"power_on_time":{"hours":0}}' 8
Check ($r.data.smart_status.passed -eq $false) 'Failed health is data, not a transport error'
Check ($r.data.power_on_time.hours -eq 0) 'Zero hours are valid'
Check ($r.error -eq '') 'Health bit must not be treated as an access failure'
$r=ParseSmart '{"smartctl":{"messages":[{"string":"Permission denied"}]}}' 2
Check ($r.error -match 'Недостаточно прав') 'Permission errors must be distinguished from I/O errors'
$r=ParseSmart 'not json' 0
Check ($null -eq $r.data -and $r.error -match 'JSON') 'Malformed output must be rejected'
$r=ParseSmart '{"model_name":"Example"}' 0
Check ($null -eq $r.data -and $r.error.Length -gt 0) 'Identity alone is not SMART'
$data='{"ata_device_statistics":{"pages":[{"table":[{"name":"Power-on Hours","value":5137,"flags":{"valid":true}},{"name":"Logical Sectors Read","value":999,"flags":{"valid":false}}]}]}}'|ConvertFrom-Json
Check ((DeviceStat $data 'Power-on Hours') -eq 5137) 'Standardized hours fallback must work'
Check ($null -eq (DeviceStat $data 'Logical Sectors Read')) 'Invalid statistics must be ignored'
Write-Host 'SMART parser: 8 scenarios passed; no disk access.'
$fixture=@([pscustomobject]@{Index=0;Model='';Size=0;DeviceID='physical0';InterfaceType='IDE'},[pscustomobject]@{Index=1;Model='Mounted';Size=2000000000000;DeviceID='physical1';InterfaceType='SCSI'},[pscustomobject]@{Index=2;Model='Unlettered SSD';Size=4000000000000;DeviceID='physical2';InterfaceType='SATA'})
$rows=@(UnmappedDisks $fixture @{1=$true})
Check ($rows.Count -eq 2) 'Mounted disk must not be duplicated'
Check ($rows[0].number -eq 0 -and $rows[0].physical -and $rows[0].size -eq 0) 'Zero-capacity disk must remain visible'
Check ($rows[1].size -eq 4000000000000 -and $rows[1].model -eq 'Unlettered SSD') 'Unlettered valid disk must retain model and size'
Check (@(UnmappedDisks @() @{}).Count -eq 0) 'Empty enumeration must stay empty'
Write-Host 'Physical disk visibility: 4 scenarios passed; no disk access.'
