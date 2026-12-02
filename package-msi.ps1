param([string]$DistributionPath)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$dist=if($DistributionPath){(Resolve-Path -LiteralPath $DistributionPath).Path}else{Join-Path $PSScriptRoot 'dist\Линия'}
$version=([regex]::Match((Get-Content Cargo.toml -Raw),'(?m)^version = "([^"]+)"')).Groups[1].Value
$out=Join-Path $PSScriptRoot "dist\Linea-$version-x64.msi"
# An ASCII staging path keeps makecab compatible with non-ASCII project paths.
$stage=Join-Path $env:TEMP ('linea-msi-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage | Out-Null
# Package only distribution assets, never runtime hardware reports or settings.
$files=@(@(Get-Item -LiteralPath (Join-Path $dist 'Линия.exe'),(Join-Path $dist 'README.md')); @(Get-ChildItem -LiteralPath (Join-Path $dist 'licenses') -File -Filter '*.txt')) | Sort-Object FullName
if(!$files.Count -or !(Test-Path (Join-Path $dist 'Линия.exe'))){throw 'Сначала соберите portable'}
$ddf=@('.OPTION EXPLICIT','.Set CabinetNameTemplate=payload.cab',('.Set DiskDirectoryTemplate="'+$stage+'"'),'.Set MaxDiskSize=0','.Set MaxCabinetSize=0','.Set CompressionType=LZX','.Set Cabinet=on','.Set Compress=on')
for($i=0;$i -lt $files.Count;$i++){$id='F'+($i+1);Copy-Item -LiteralPath $files[$i].FullName -Destination (Join-Path $stage $id);$ddf+=('"'+(Join-Path $stage $id)+'" '+$id)}
$ddf | Set-Content -LiteralPath (Join-Path $stage 'payload.ddf') -Encoding ASCII
& "$env:SystemRoot\System32\makecab.exe" /F (Join-Path $stage 'payload.ddf') | Out-Null
if($LASTEXITCODE -ne 0){throw 'makecab failed'}
$msi=Join-Path $stage 'linea.msi'
$installer=New-Object -ComObject WindowsInstaller.Installer
$db=$installer.OpenDatabase($msi,3)
function Sql([string]$s){$view=$db.OpenView($s);try{$view.Execute()}finally{$view.Close()}}
function Insert([string]$table,[string[]]$columns,[object[]]$values){
    $col=($columns|ForEach-Object{'`'+$_+'`'}) -join ','
    $params=($values|ForEach-Object{'?'}) -join ','
    $view=$db.OpenView("INSERT INTO ``$table`` ($col) VALUES ($params)")
    $record=$installer.CreateRecord($values.Count)
    for($j=0;$j -lt $values.Count;$j++){if($values[$j] -is [int]){$record.IntegerData($j+1)=$values[$j]}else{$record.StringData($j+1)=[string]$values[$j]}}
    try{$view.Execute($record)}finally{$view.Close()}
}
Sql 'CREATE TABLE `Property` (`Property` CHAR(72) NOT NULL, `Value` CHAR(0) LOCALIZABLE PRIMARY KEY `Property`)'
Sql 'CREATE TABLE `Directory` (`Directory` CHAR(72) NOT NULL, `Directory_Parent` CHAR(72), `DefaultDir` CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY `Directory`)'
Sql 'CREATE TABLE `Component` (`Component` CHAR(72) NOT NULL, `ComponentId` CHAR(38), `Directory_` CHAR(72) NOT NULL, `Attributes` SHORT NOT NULL, `Condition` CHAR(255), `KeyPath` CHAR(72) PRIMARY KEY `Component`)'
Sql 'CREATE TABLE `Feature` (`Feature` CHAR(38) NOT NULL, `Feature_Parent` CHAR(38), `Title` CHAR(64) LOCALIZABLE, `Description` CHAR(255) LOCALIZABLE, `Display` SHORT, `Level` SHORT NOT NULL, `Directory_` CHAR(72), `Attributes` SHORT NOT NULL PRIMARY KEY `Feature`)'
Sql 'CREATE TABLE `FeatureComponents` (`Feature_` CHAR(38) NOT NULL, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Feature_`, `Component_`)'
Sql 'CREATE TABLE `File` (`File` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) NOT NULL LOCALIZABLE, `FileSize` LONG NOT NULL, `Version` CHAR(72), `Language` CHAR(20), `Attributes` SHORT, `Sequence` SHORT NOT NULL PRIMARY KEY `File`)'
Sql 'CREATE TABLE `Media` (`DiskId` SHORT NOT NULL, `LastSequence` SHORT NOT NULL, `DiskPrompt` CHAR(64) LOCALIZABLE, `Cabinet` CHAR(255), `VolumeLabel` CHAR(32), `Source` CHAR(72) PRIMARY KEY `DiskId`)'
Sql 'CREATE TABLE `Registry` (`Registry` CHAR(72) NOT NULL, `Root` SHORT NOT NULL, `Key` CHAR(255) NOT NULL LOCALIZABLE, `Name` CHAR(255) LOCALIZABLE, `Value` CHAR(0) LOCALIZABLE, `Component_` CHAR(72) NOT NULL PRIMARY KEY `Registry`)'
Sql 'CREATE TABLE `Shortcut` (`Shortcut` CHAR(72) NOT NULL, `Directory_` CHAR(72) NOT NULL, `Name` CHAR(128) NOT NULL LOCALIZABLE, `Component_` CHAR(72) NOT NULL, `Target` CHAR(255) NOT NULL, `Arguments` CHAR(255), `Description` CHAR(255) LOCALIZABLE, `Hotkey` SHORT, `Icon_` CHAR(72), `IconIndex` SHORT, `ShowCmd` SHORT, `WkDir` CHAR(72) PRIMARY KEY `Shortcut`)'
Sql 'CREATE TABLE `RemoveFile` (`FileKey` CHAR(72) NOT NULL, `Component_` CHAR(72) NOT NULL, `FileName` CHAR(255) LOCALIZABLE, `DirProperty` CHAR(72) NOT NULL, `InstallMode` SHORT NOT NULL PRIMARY KEY `FileKey`)'
Sql 'CREATE TABLE `InstallExecuteSequence` (`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`)'
Sql 'CREATE TABLE `InstallUISequence` (`Action` CHAR(72) NOT NULL, `Condition` CHAR(255), `Sequence` SHORT PRIMARY KEY `Action`)'
Sql 'CREATE TABLE `Upgrade` (`UpgradeCode` CHAR(38) NOT NULL, `VersionMin` CHAR(20), `VersionMax` CHAR(20), `Language` CHAR(255), `Attributes` LONG NOT NULL, `Remove` CHAR(255), `ActionProperty` CHAR(72) NOT NULL PRIMARY KEY `UpgradeCode`, `VersionMin`, `VersionMax`, `Language`, `Attributes`)'
$product='{'+[guid]::NewGuid().ToString().ToUpper()+'}'
$upgrade='{6E9C6B19-2712-450C-B834-0DB3825354FD}'
foreach($p in @{ProductCode=$product;UpgradeCode=$upgrade;ProductName='Linea';ProductVersion=$version;Manufacturer='Linea';ProductLanguage='1033';INSTALLLEVEL='1';ARPNOMODIFY='1';ARPNOREPAIR='1';SecureCustomProperties='PREVIOUSVERSIONS';MSIFASTINSTALL='7'}.GetEnumerator()){Insert Property @('Property','Value') @($p.Key,$p.Value)}
foreach($d in @(@('TARGETDIR','','SourceDir'),@('LocalAppDataFolder','TARGETDIR','.'),@('ProgramsFolder','LocalAppDataFolder','Programs'),@('INSTALLDIR','ProgramsFolder','Linea'),@('LICENSEDIR','INSTALLDIR','licenses'),@('ProgramMenuFolder','TARGETDIR','.'),@('MENUDIR','ProgramMenuFolder','Linea'))){Insert Directory @('Directory','Directory_Parent','DefaultDir') $d}
Insert Feature @('Feature','Title','Display','Level','Directory_','Attributes') @('Main','Linea',1,1,'INSTALLDIR',0)
for($i=0;$i -lt $files.Count;$i++){
    $f=$files[$i];$id='F'+($i+1);$component='C'+($i+1);$dir=if($f.Directory.Name -eq 'licenses'){'LICENSEDIR'}else{'INSTALLDIR'}
    # Stable per-path GUIDs preserve component identity across upgrades.
    $md5=[Security.Cryptography.MD5]::Create();try{$hash=$md5.ComputeHash([Text.Encoding]::UTF8.GetBytes('Linea/'+$dir+'/'+$f.Name))}finally{$md5.Dispose()};$guid='{'+([guid]::new($hash)).ToString().ToUpper()+'}'
    Insert Component @('Component','ComponentId','Directory_','Attributes','KeyPath') @($component,$guid,$dir,256,$id)
    Insert FeatureComponents @('Feature_','Component_') @('Main',$component)
    $name=if($f.Extension -eq '.exe'){'linea.exe'}else{$f.Name}
    Insert File @('File','Component_','FileName','FileSize','Attributes','Sequence') @($id,$component,$name,[int]$f.Length,512,($i+1))
    if($f.Extension -eq '.exe'){$exeFile=$id}
}
Insert Component @('Component','ComponentId','Directory_','Attributes','KeyPath') @('Menu','{258336F8-3CA5-4E81-A57A-B6751775F16F}','MENUDIR',260,'Installed')
Insert Registry @('Registry','Root','Key','Name','Value','Component_') @('Installed',1,'Software\Linea','Installed','#1','Menu')
Insert FeatureComponents @('Feature_','Component_') @('Main','Menu')
Insert Shortcut @('Shortcut','Directory_','Name','Component_','Target','Description','ShowCmd','WkDir') @('StartMenu','MENUDIR','Linea','Menu',('[#'+$exeFile+']'),'Hardware, drivers and disk tools',1,'INSTALLDIR')
Insert RemoveFile @('FileKey','Component_','DirProperty','InstallMode') @('MenuFolder','Menu','MENUDIR',2)
Insert Media @('DiskId','LastSequence','Cabinet') @(1,$files.Count,'#payload.cab')
Insert Upgrade @('UpgradeCode','VersionMin','VersionMax','Attributes','ActionProperty') @($upgrade,'0.0.0',$version,513,'PREVIOUSVERSIONS')
$actions=@(@('FindRelatedProducts','',25),@('LaunchConditions','',100),@('CostInitialize','',800),@('FileCost','',900),@('CostFinalize','',1000),@('InstallValidate','',1400),@('InstallInitialize','',1500),@('RemoveExistingProducts','PREVIOUSVERSIONS',1510),@('ProcessComponents','',1600),@('UnpublishFeatures','',1800),@('RemoveShortcuts','',3200),@('RemoveRegistryValues','',2600),@('RemoveFiles','',3500),@('InstallFiles','',4000),@('CreateShortcuts','',4500),@('WriteRegistryValues','',5000),@('RegisterUser','',6000),@('RegisterProduct','',6100),@('PublishFeatures','',6300),@('PublishProduct','',6400),@('InstallFinalize','',6600))
foreach($a in $actions){Insert InstallExecuteSequence @('Action','Condition','Sequence') $a}
foreach($a in @(@('FindRelatedProducts','',25),@('CostInitialize','',800),@('FileCost','',900),@('CostFinalize','',1000),@('ExecuteAction','',1300))){Insert InstallUISequence @('Action','Condition','Sequence') $a}
$stream=$db.OpenView('INSERT INTO `_Streams` (`Name`,`Data`) VALUES (?,?)');$record=$installer.CreateRecord(2);$record.StringData(1)='payload.cab';$record.SetStream(2,(Join-Path $stage 'payload.cab'));$stream.Execute($record);$stream.Close()
$summary=$db.SummaryInformation(20);$summary.Property(2)='Linea Installer';$summary.Property(3)='Hardware, drivers and disk tools';$summary.Property(7)='x64;1033';$summary.Property(9)='{'+[guid]::NewGuid().ToString().ToUpper()+'}';$summary.Property(14)=200;$summary.Property(15)=10;$summary.Persist();$db.Commit()
[Runtime.InteropServices.Marshal]::FinalReleaseComObject($db)|Out-Null
Copy-Item -LiteralPath $msi -Destination $out -Force
@{productCode=$product;upgradeCode=$upgrade;version=$version;path=$out;sha256=(Get-FileHash -LiteralPath $out).Hash} | ConvertTo-Json | Set-Content 'dist\msi-manifest.json' -Encoding UTF8
Write-Host "MSI готов: $out"
