param([string]$Stage,[string]$Profile="debug")
$exe = Join-Path $PSScriptRoot "target\$Profile\lumen.exe"
$proc=Start-Process -FilePath $exe -PassThru -WindowStyle Hidden -RedirectStandardError "$PSScriptRoot\target\errors.txt"
try {
 Start-Sleep -Seconds 3
 $proc.Refresh()
 $start=$proc.TotalProcessorTime
 $watch=[Diagnostics.Stopwatch]::StartNew()
 Start-Sleep -Seconds 5
 $proc.Refresh()
 if($proc.HasExited){Get-Content "$PSScriptRoot\target\errors.txt";throw "Exited $($proc.ExitCode)"}
 "$Stage | {0:N3}% of one core | {1:N1} MiB working set | {2:N1} MiB private | HWND {3}" -f (($proc.TotalProcessorTime-$start).TotalSeconds*100/$watch.Elapsed.TotalSeconds),($proc.WorkingSet64/1MB),($proc.PrivateMemorySize64/1MB),$proc.MainWindowHandle
 Get-Content "$PSScriptRoot\target\errors.txt"
 try {
 $samples=(Get-Counter "\GPU Engine(pid_$($proc.Id)_*)\Utilization Percentage" -SampleInterval 1 -MaxSamples 3 -ErrorAction Stop).CounterSamples
 $samples | Measure-Object CookedValue -Maximum | Select-Object Count,Maximum
 }catch { Write-Output "GPU counter unavailable: $_" }
} finally {if(!$proc.HasExited){$proc.Kill();$proc.WaitForExit()}}


