$ErrorActionPreference='Stop'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding($false)
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
function Get-Catalog($type,$parent){
    $xml=[xml](Invoke-WebRequest "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=$type&ParentID=$parent" -UseBasicParsing -TimeoutSec 12).Content
    @($xml.LookupValueSearch.LookupValues.LookupValue)
}
$result=@()
$gpus=@(Get-CimInstance Win32_VideoController | Where-Object Name -match 'NVIDIA.*GeForce')
foreach($gpu in $gpus){
    $row=[ordered]@{name=[string]$gpu.Name;installed='';latest='';date='';url='';error='';channel='Game Ready WHQL';checkedAt=(Get-Date).ToString('o')}
    try{
        $parts=$gpu.DriverVersion.Split('.')
        if($parts.Count -eq 4){$n=([int]$parts[2]%10)*10000+[int]$parts[3];$row.installed=('{0}.{1:00}' -f [math]::Floor($n/100),($n%100))}
        $os=Get-CimInstance Win32_OperatingSystem
        if(!$os.OSArchitecture.Contains('64')){throw 'Автопроверка NVIDIA поддерживает Windows x64.'}
        $osId=if([int]$os.BuildNumber -ge 22000){135}else{57}
        $series=Get-Catalog 2 1
        $name=([string]$gpu.Name -replace '^NVIDIA\s+','').Trim()
        $mobile=$name -match 'Laptop|Notebook|\d{3,4}M\b|MX\d'
        $family=if($name -match '(RTX|GTX)\s+(\d{2})\d{2}'){$Matches[2]}else{''}
        if($family){$series=@($series|Where-Object { $_.Name -match "$family Series" -and (($_.Name -match 'Notebooks') -eq $mobile) })}
        $found=$null;$seriesId=$null
        foreach($s in ($series|Select-Object -First 16)){
            $products=Get-Catalog 3 $s.Value
            $found=$products|Where-Object { (($_.Name -replace '^NVIDIA\s+','').Trim()) -eq $name }|Select-Object -First 1
            if($found){$seriesId=$s.Value;break}
        }
        if(!$found){throw 'Модель не сопоставлена с каталогом NVIDIA. Используйте ручной поиск.'}
        $url="https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psid=$seriesId&pfid=$($found.Value)&osID=$osId&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&qnf=0&sort1=1&numberOfResults=1"
        $data=Invoke-RestMethod $url -TimeoutSec 20
        $info=$data.IDS[0].downloadInfo
        if($data.Success -ne '1' -or $info.Success -ne '1' -or $info.Version -notmatch '^\d+\.\d+$'){throw 'Каталог NVIDIA не вернул проверяемую версию.'}
        if($info.DetailsURL -notmatch '^https://www\.nvidia\.com/'){throw 'Некорректная ссылка в ответе NVIDIA.'}
        $row.latest=[string]$info.Version;$row.date=[string]$info.ReleaseDateTime;$row.url=[string]$info.DetailsURL
    }catch{$row.error=$_.Exception.Message}
    $result+= $row
}
ConvertTo-Json -InputObject @($result) -Depth 5 -Compress
