param([switch]$Lite,[switch]$Benchmark)
$ErrorActionPreference="Stop"
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public class LumenTest {
 public static void Click(IntPtr h,int pt){
 PostMessage(h,512,0,pt); PostMessage(h,513,1,pt); PostMessage(h,514,0,pt);
 }
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int msg,int w,int l);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
}
"@
$env:LOCALAPPDATA=Join-Path $PSScriptRoot "target/smoke"
$dir=Join-Path $env:LOCALAPPDATA Lumen
New-Item -ItemType Directory -Force $dir |Out-Null
'{"elapsed":{"secs":1497,"nanos":0}}' |Set-Content "$dir/state.json" -Encoding ascii
if($Benchmark){'{}' | Set-Content "$dir/state.json" -Encoding ascii}
$exe=if($Lite){"./LumenLite.exe"}else{"target/debug/lumen.exe"}
$p=Start-Process $exe -WindowStyle Hidden -PassThru -RedirectStandardError target/smoke.log
try{
Start-Sleep -Seconds 3
$p.Refresh()
$h=$p.MainWindowHandle
if(!$h){throw "Missing test window"}
$scale=[LumenTest]::GetDpiForWindow($h)/96
function Invoke-LumenClick($x,$y){
 $pt=([int]($y*$scale)*65536+[int]($x*$scale))
 [LumenTest]::Click($h,$pt)
 Start-Sleep -Milliseconds 850
}
function Measure-LumenPhase($phase) {
 $p.Refresh()
 $cpu=$p.TotalProcessorTime
 $watch=[Diagnostics.Stopwatch]::StartNew()
 Start-Sleep -Seconds 5
 $p.Refresh()
 "$phase | {0:N3}% core | {1:N1} MiB working set | {2:N1} MiB private" -f (($p.TotalProcessorTime-$cpu).TotalSeconds*100/$watch.Elapsed.TotalSeconds),($p.WorkingSet64/1MB),($p.PrivateMemorySize64/1MB)
}
if($Benchmark){
 Measure-LumenPhase Idle
 Invoke-LumenClick 200 456
 Measure-LumenPhase Running
 Invoke-LumenClick 328 40
 if([LumenTest]::IsWindowVisible($h)){throw "Minimize failed"}
 Measure-LumenPhase Tray
 [void][LumenTest]::PostMessage($h,16,0,0)
 [void]$p.WaitForExit(2000)
 $state=Get-Content "$dir/state.json" -Raw | ConvertFrom-Json
 if($state.today.secs -lt 10){throw "Timer did not run in tray"}
 return
}
Invoke-LumenClick 200 456
Start-Sleep -Seconds 4
Invoke-LumenClick 232 40
Invoke-LumenClick 232 376
Invoke-LumenClick 200 488
Invoke-LumenClick 296 40
Invoke-LumenClick 200 40
if([LumenTest]::IsWindowVisible($h)){throw "Minimize failed"}
[void][LumenTest]::PostMessage($h,32861,1,514)
Start-Sleep -Milliseconds 600
if(![LumenTest]::IsWindowVisible($h)){throw "Tray restore failed"}
[void][LumenTest]::PostMessage($h,16,0,0)
[void]$p.WaitForExit(2000)
$state=Get-Content "$dir/state.json" -Raw | ConvertFrom-Json
if($state.count -ne 1 -or $state.today.secs -ne 3 -or $state.mode -ne "Short" -or !$state.compact -or ($state.rgb -join ",") -ne "255,149,178"){throw "Session or theme assertion failed"}
if(!(Select-String -Path target/smoke.log -Pattern "Notification: 1, sound: 1" -Quiet)){throw "Alert request failed"}
"Smoke test passed"
}finally{
 if(!$p.HasExited){$p.Kill()}
 Get-Content target/smoke.log |Where-Object {$_ -notmatch '^frame'} | Select-Object -First 10
}
