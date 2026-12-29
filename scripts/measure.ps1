# Windows PowerShell 7. Compare two release directories against one unchanged tree.
# ./scripts/measure.ps1 -Baseline ../base/target/release -Candidate target/release -Root src
# For each desktop workload, start one build, wait for indexing, then run e.g.
# ./scripts/measure.ps1 -ProcessId (Get-Process rustary).Id -Scenario 'main-hidden-both'
[CmdletBinding(DefaultParameterSetName='Compare')]
param(
    [Parameter(Mandatory,ParameterSetName='Compare')][string]$Baseline,
    [Parameter(Mandatory,ParameterSetName='Compare')][string]$Candidate,
    [Parameter(Mandatory,ParameterSetName='Compare')][string]$Root,
    [Parameter(ParameterSetName='Compare')][string]$Query = 'file: popup.rs',
    [Parameter(Mandatory,ParameterSetName='Desktop')][int]$ProcessId,
    [Parameter(Mandatory,ParameterSetName='Desktop')][string]$Scenario,
    [ValidateRange(3,101)][int]$Samples = 11
)
#Requires -Version 7.2
$ErrorActionPreference = 'Stop'

if ($PSCmdlet.ParameterSetName -eq 'Desktop') {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = Get-Process -Id $ProcessId
    $exe = $process.Path
    $initialCpu = $process.TotalProcessorTime.TotalSeconds
    for ($i = 0; $i -lt $Samples; $i++) {
        if ($i) { Start-Sleep -Seconds 2 }
        $data = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$ProcessId"
        $process.Refresh()
        if (!$data -or $process.HasExited) { throw 'Target unavailable' }
        $cpu = $process.TotalProcessorTime.TotalSeconds - $initialCpu
        $seconds = $watch.Elapsed.TotalSeconds
        [pscustomobject]@{
            Scenario = $Scenario
            Executable = $exe
            Seconds = $seconds
            PrivateWorkingSetBytes = $data.WorkingSetPrivate
            PrivateCommittedBytes = $data.PrivateBytes
            WorkingSetBytes = $data.WorkingSet
            CpuSeconds = $cpu
            CumulativePercentOfOneCore = 100 * $cpu / $seconds
        }
    }
    return
}

$tree = (Get-Item -LiteralPath $Root).FullName
$dirs = @{ Main = $Baseline; Feature = $Candidate }
# Discard the first pair to warm the filesystem cache.
for ($i = 0; $i -le $Samples; $i++) {
    $order = if ($i % 2) { 'Feature','Main' } else { 'Main','Feature' }
    foreach ($build in $order) {
        $dir = $dirs[$build]
        $cli = Join-Path $dir 'find-local.exe'
        $result = & $cli $tree $Query 2>&1
        if ($LASTEXITCODE) { throw "$build failed: $result" }
        if (!$i) { continue }
        $stats = $result | Where-Object { "$_" -match '^\d+ entries, \d+ skipped, scan .+, query .+' }
        if (!$stats) { throw "Missing CLI timing for $build" }
        [pscustomobject]@{
            Build = $build
            Trial = $i
            RustaryBytes = (Get-Item (Join-Path $dir 'rustary.exe')).Length
            CliBytes = (Get-Item $cli).Length
            Timing = "$stats"
        }
    }
}
