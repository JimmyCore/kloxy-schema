# Verify activation with two inert local fixtures. No application or installer is executed from them.
$ErrorActionPreference = 'Stop'
$install = Join-Path $PSScriptRoot 'desktop-install.ps1'
$root = Join-Path $env:TEMP ('Kloxy test ' + [guid]::NewGuid())
[void](New-Item -ItemType Directory -Path $root)
function New-TestDistribution([string]$Version) {
    $dir = Join-Path $root $Version
    [void](New-Item -ItemType Directory -Path $dir)
    $manifest = [ordered]@{version=$Version;channel='test';format=1;worker='embedded';contract=1;files=@{}}
    foreach ($name in 'kloxy.exe','kloxy-cli.exe','engineering-sdk.md','schema-norms.md','heating.ts','heating.json',
            'standard.json','compact.json','cooling.json','rooms.json','combined.json','ventilation.json','native.d.ts','engineering.d.ts') {
        $path = Join-Path $dir $name
        [IO.File]::WriteAllText($path,($name + $Version))
        $manifest.files[$name] = @{size=(Get-Item -LiteralPath $path).Length;sha256=(Get-FileHash -LiteralPath $path).Hash}
    }
    $index = Join-Path $dir 'manifest.json'
    [IO.File]::WriteAllText($index,($manifest | ConvertTo-Json -Depth 5))
    return @{Package=$dir;Id=(Get-FileHash -LiteralPath $index).Hash.ToLowerInvariant()}
}
function Assert-Refused([scriptblock]$Action) {
    try { & $Action } catch { return }
    throw 'Expected refusal.'
}
try {
$first = New-TestDistribution '0.1.0'
$second = New-TestDistribution '0.1.1'
$target = Join-Path $root 'Test profile'
$state = Join-Path $target 'kloxy-test.json'
[void](& $install @first -Root $target -Action Preview)
if (Test-Path -LiteralPath $target) { throw 'Preview created the destination.' }
[void](& $install @first -Root $target -Action Install)
$original = (Get-FileHash -LiteralPath $state).Hash
[void](New-Item -ItemType Directory -Path (Join-Path $target '.staging-interrupted'))
$manifestPath = Join-Path $second.Package 'manifest.json'
$manifest = [IO.File]::ReadAllText($manifestPath)
foreach ($field in 'worker','contract','version') {
    $bad = $manifest | ConvertFrom-Json
    $bad.$field = if ($field -eq 'version') { '9.9.9' } else { 'unsupported' }
    [IO.File]::WriteAllText($manifestPath,($bad | ConvertTo-Json -Depth 5))
    $badId = (Get-FileHash -LiteralPath $manifestPath).Hash
    Assert-Refused { & $install -Root $target -Action Install -Package $second.Package -Id $badId }
}
[IO.File]::WriteAllText($manifestPath,$manifest)
$cli = Join-Path $second.Package 'kloxy-cli.exe'
$bytes = [IO.File]::ReadAllBytes($cli)
[IO.File]::Copy((Join-Path $first.Package 'kloxy-cli.exe'),$cli,$true)
Assert-Refused { & $install @second -Root $target -Action Install }
[IO.File]::WriteAllBytes($cli,$bytes)
Assert-Refused { & $install -Root $target -Action Install -Package $first.Package -Id $second.Id }
if ((Get-FileHash -LiteralPath $state).Hash -ne $original) { throw 'Rejected upgrade changed activation.' }
[void](& $install @second -Root $target -Action Install)
[void](& $install @second -Root $target -Action Install)
Assert-Refused { & $install @first -Root $target -Action Install }
Assert-Refused { & $install @first -Root $target -Action Preview }
[void](& $install @second -Root $target -Action Verify)
[void](& $install @first -Root $target -Action Rollback)
[void](& $install @first -Root $target -Action Verify)
Assert-Refused { & $install @second -Root $target -Action Verify }
Write-Output 'Package activation, rejection and rollback passed.'
} finally {
    $absolute = [IO.Path]::GetFullPath($root)
    if ([IO.Path]::GetDirectoryName($absolute) -eq [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') -and
        [IO.Path]::GetFileName($absolute) -match '^Kloxy test [0-9a-f-]{36}$') {
        Remove-Item -LiteralPath $absolute -Recurse -Force
    }
}
