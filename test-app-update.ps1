$ErrorActionPreference='Stop'
$fixture=Join-Path $env:TEMP ('linea-update-test-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $fixture | Out-Null
$shell=Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
$stub=Join-Path $fixture 'stub.exe'
$script="Add-Type -TypeDefinition 'public class UpdateFixture { public static void Main() {} }' -OutputAssembly '"+$stub.Replace("'","''")+"' -OutputType ConsoleApplication"
& $shell -NoProfile -EncodedCommand ([Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script)))
if($LASTEXITCODE -ne 0){throw 'Fixture compilation failed'}
$helper=Join-Path $fixture 'apply.ps1'
[IO.File]::WriteAllText($helper,[IO.File]::ReadAllText((Join-Path $PSScriptRoot 'src/app_update_apply.ps1')),[Text.UTF8Encoding]::new($true))
$previousLocal=$env:LOCALAPPDATA
try {
 $env:LOCALAPPDATA=Join-Path $fixture 'profile'
 foreach($mode in @('success','bad-hash','rollback')){
  $case=Join-Path $fixture $mode;$target=Join-Path $case 'target';$payload=Join-Path $case 'stage/Линия'
  New-Item -ItemType Directory -Force -Path $target,$payload | Out-Null
  $exe=Join-Path $target 'Линия.exe';Copy-Item -LiteralPath $stub -Destination $exe
  Copy-Item -LiteralPath $stub -Destination (Join-Path $payload 'Линия.exe')
  [IO.File]::AppendAllText((Join-Path $payload 'Линия.exe'),'new-build')
  [IO.File]::WriteAllText((Join-Path $target 'README.md'),'old-readme');[IO.File]::WriteAllText((Join-Path $target 'linea-settings.json'),'keep-settings')
  [IO.File]::WriteAllText((Join-Path $payload 'README.md'),'new-readme')
  $oldHash=(Get-FileHash -LiteralPath $exe).Hash
  $zip=Join-Path $case 'update.zip';Compress-Archive -LiteralPath $payload -DestinationPath $zip
  $hash=if($mode -eq 'bad-hash'){'0'*64}else{(Get-FileHash -LiteralPath $zip).Hash}
  $lock=$null
  if($mode -eq 'rollback'){$lock=[IO.File]::Open((Join-Path $target 'README.md'),[IO.FileMode]::Open,[IO.FileAccess]::ReadWrite,[IO.FileShare]::None)}
  try{& $shell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $helper -Archive $zip -TargetExe $exe -ExpectedHash $hash -ParentId 2147483647;$exit=$LASTEXITCODE}finally{if($lock){$lock.Dispose()}}
  $result=Get-Content -LiteralPath (Join-Path $env:LOCALAPPDATA 'Linea/update-result.json') -Raw|ConvertFrom-Json
  if($mode -eq 'success'){
   if($exit -ne 0 -or !$result.success -or [IO.File]::ReadAllText((Join-Path $target 'README.md')) -ne 'new-readme' -or (Get-FileHash -LiteralPath $exe).Hash -eq $oldHash){throw 'Update failed'}
  }else{if($exit -eq 0 -or $result.success -or (Get-FileHash -LiteralPath $exe).Hash -ne $oldHash -or [IO.File]::ReadAllText((Join-Path $target 'README.md')) -ne 'old-readme'){throw "Recovery failed: $mode"}}
  if($mode -eq 'rollback' -and $result.modifiedFiles -lt 1){throw 'Rollback did not exercise a modified file'}
  if([IO.File]::ReadAllText((Join-Path $target 'linea-settings.json')) -ne 'keep-settings'){throw 'Settings modified'}
  Write-Output "PASS $mode"
 }
}finally{$env:LOCALAPPDATA=$previousLocal}
Write-Output "Fixtures: $fixture"
