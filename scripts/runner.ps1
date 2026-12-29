# Isolated Windows runner only. Exercise the same indexed tree in both GUI builds.
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Probe {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr FindWindow(string name, string title);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr window, out int process);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr window, int mode);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr w, string text);
}
'@
if ([Probe]::FindWindow('Rustary',[NullString]::Value) -ne [IntPtr]::Zero) { throw 'Rustary already running' }
foreach ($build in 'baseline/target/release','target/release') {
    $app = Start-Process "$build/rustary.exe" -ArgumentList 'src' -PassThru
    try {
        Start-Sleep -Seconds 3
        $window = [Probe]::FindWindow('Rustary',[NullString]::Value)
        $owner = 0
        [void][Probe]::GetWindowThreadProcessId($window,[ref]$owner)
        if ($owner -ne $app.Id) { throw 'Unexpected window owner' }
        $edit = [Probe]::GetDlgItem($window,1)
        $list = [Probe]::GetDlgItem($window,2)
        foreach ($mode in 'hidden','search') {
            if ($mode -eq 'hidden') {
                [void][Probe]::ShowWindow($window,0)
            } else {
                [void][Probe]::ShowWindow($window,4)
            }
            Start-Sleep -Seconds 1
            if ([Probe]::IsWindowVisible($window) -ne ($mode -eq 'search')) { throw 'Visibility mismatch' }
            $app.Refresh()
            $cpu = $app.TotalProcessorTime
            $timer = [Diagnostics.Stopwatch]::StartNew()
            if ($mode -eq 'hidden') {
                Start-Sleep -Seconds 10
            } else {
                for ($i=0; $i -lt 100; $i++) {
                    $query = @('popup.rs','no_such_hit_842')[$i%2]
                    [void][Probe]::SendMessage($edit,12,0,$query)
                    Start-Sleep -Milliseconds 100
                    $count = [Probe]::SendMessage($list,0x18b,0,$null).ToInt32()
                    if ($count -ne (1-$i%2)) { throw "Unexpected result count $count for $query" }
                }
            }
            $timer.Stop()
            $app.Refresh()
            $pct = ($app.TotalProcessorTime-$cpu).TotalSeconds * 100 / $timer.Elapsed.TotalSeconds
            $data = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($app.Id)"
            if (!$data) { throw 'Missing process sample' }
            Write-Host "PROBE $build $mode cpuOneCore=$pct privateWS=$($data.WorkingSetPrivate) privateBytes=$($data.PrivateBytes) WS=$($data.WorkingSet)"
        }
    } finally {
        if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
    }
}
