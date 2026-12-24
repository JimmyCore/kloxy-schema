# Install an independently identified test package without changing user data or system settings.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Preview','Install','Rollback','Verify')][string]$Action,
    [Parameter(Mandatory)][string]$Root,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Id,
    [string]$Package
)
$ErrorActionPreference = 'Stop'
$Id = $Id.ToLowerInvariant()
$Root = [IO.Path]::GetFullPath($Root)
$files = @('kloxy.exe','kloxy-cli.exe','engineering-sdk.md','schema-norms.md','heating.ts','heating.json',
    'standard.json','compact.json','cooling.json','rooms.json','combined.json','ventilation.json','native.d.ts','engineering.d.ts')

function Assert-LocalItem([string]$Path, [bool]$Directory) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.PSIsContainer -ne $Directory -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected file type: $Path"
    }
}
function Assert-Distribution([string]$Folder, [string]$Identity) {
    Assert-LocalItem $Folder $true
    $file = Join-Path $Folder 'manifest.json'
    Assert-LocalItem $file $false
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $Identity) { throw 'Package identity changed.' }
    $manifest = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($manifest.format -ne 1 -or $manifest.contract -ne 1 -or $manifest.channel -ne 'test' -or $manifest.worker -ne 'embedded' -or $manifest.version -notin @('0.1.0','0.1.1')) {
        throw 'Unsupported distribution.'
    }
    if (@($manifest.files.PSObject.Properties).Count -ne $files.Count) { throw 'Unexpected component list.' }
    if (@(Get-ChildItem -LiteralPath $Folder -Force).Count -ne ($files.Count + 1)) { throw 'Unexpected distribution contents.' }
    foreach ($name in $files) {
        $path = Join-Path $Folder $name
        Assert-LocalItem $path $false
        $required = $manifest.files.$name
        if (!$required -or $required.size -le 0 -or $required.sha256 -notmatch '^[a-f0-9]{64}$' -or (Get-Item -LiteralPath $path).Length -ne $required.size -or
            (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $required.sha256) {
            throw "Component mismatch: $name"
        }
    }
    return $manifest.version
}
function Assert-Upgrade([string]$From, [string]$To) {
    if ($From -and [version]$To -lt [version]$From) { throw 'Use rollback to restore the previous version.' }
}
function Read-Activation {
    if (!(Test-Path -LiteralPath $state)) { return }
    Assert-LocalItem $state $false
    $current = Get-Content -LiteralPath $state -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($current.format -ne 1 -or $current.active -isnot [string] -or $current.active -cnotmatch '^[a-f0-9]{64}$' -or
        ($null -ne $current.previous -and ($current.previous -isnot [string] -or $current.previous -cnotmatch '^[a-f0-9]{64}$'))) { throw 'Invalid test installation.' }
    return $current
}

$state = Join-Path $Root 'kloxy-test.json'
$destination = Join-Path $Root $Id
if (Test-Path -LiteralPath $Root) { Assert-LocalItem $Root $true }
if ($Action -in 'Preview','Install') {
    if (!$Package) { throw 'Package directory required.' }
    $Package = (Get-Item -LiteralPath $Package).FullName
    $version = Assert-Distribution $Package $Id
}
if ($Action -eq 'Preview') {
    $current = Read-Activation
    $from = if ($current) { Assert-Distribution (Join-Path $Root $current.active) $current.active }
    Assert-Upgrade $from $version
    [ordered]@{fromVersion=$from;migration='none';active=$current.active;proposed=$Id;version=$version;userDataChanges=@();destination=$destination} | ConvertTo-Json
    return
}
if ($Action -eq 'Verify') {
    if ((Read-Activation).active -ne $Id) { throw 'Inactive package.' }
    $version = Assert-Distribution $destination $Id
    [ordered]@{active=$Id;version=$version;directory=$destination} | ConvertTo-Json
    return
}
if (!(Test-Path -LiteralPath $Root)) {
    if ($Action -eq 'Rollback') { throw 'No previous installation.' }
    [void][IO.Directory]::CreateDirectory($Root)
}
$lockPath = Join-Path $Root '.kloxy-install.lock'
if (Test-Path -LiteralPath $lockPath) { Assert-LocalItem $lockPath $false }
$lock = [IO.File]::Open($lockPath,'OpenOrCreate','ReadWrite','None')
try {
    $current = Read-Activation
    if ($Action -eq 'Rollback' -and $current.previous -ne $Id) { throw 'Not the retained previous package.' }
    if ($Action -eq 'Install' -and $current -and $current.active -ne $Id) {
        Assert-Upgrade (Assert-Distribution (Join-Path $Root $current.active) $current.active) $version
    }
    if ($Action -eq 'Install' -and !(Test-Path -LiteralPath $destination)) {
        $stage = Join-Path $Root ('.staging-' + [guid]::NewGuid())
        [void](New-Item -ItemType Directory -Path $stage)
        foreach ($name in ($files + 'manifest.json')) {
            [IO.File]::Copy((Join-Path $Package $name),(Join-Path $stage $name),$false)
        }
        [void](Assert-Distribution $stage $Id)
        [IO.Directory]::Move($stage,$destination)
    }
    $version = Assert-Distribution $destination $Id
    if ($current.active -ne $Id) {
        $next = Join-Path $Root ('.activation-' + [guid]::NewGuid())
        $record = [ordered]@{format=1;active=$Id;previous=$current.active} | ConvertTo-Json
        [IO.File]::WriteAllText($next,$record)
        if ($current) { [IO.File]::Replace($next,$state,(Join-Path $Root ('.previous-' + [guid]::NewGuid()))) }
        else { [IO.File]::Move($next,$state) }
    }
    [ordered]@{active=$Id;version=$version;directory=$destination} | ConvertTo-Json
} finally {
    $lock.Dispose()
}
