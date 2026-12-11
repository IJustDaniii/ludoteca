# Mide el arranque, la RAM y la CPU en reposo de Ludoteca con una biblioteca de prueba de N juegos.
# Uso (PowerShell):  .\scripts\measure.ps1 -Exe ".\src-tauri\target\release\ludoteca.exe" -Games 1000
# Usa una carpeta de datos temporal (LUDOTECA_DATA_DIR): nunca toca tus datos reales.
# Abre la ventana de la app unos segundos; ciérrala tú o deja que el script la cierre al terminar.
param(
  [string]$Exe = ".\src-tauri\target\release\ludoteca.exe",
  [int]$Games = 1000,
  [int]$IdleSeconds = 30
)

$ErrorActionPreference = "Stop"
$data = Join-Path $env:TEMP "ludoteca-measure-$(Get-Random)"
New-Item -ItemType Directory -Force $data | Out-Null
$env:LUDOTECA_DATA_DIR = $data
$env:LUDOTECA_SEED = "$Games"

function Tree-Pids($rootPid) {
  $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
  $ids = @($rootPid); $queue = @($rootPid)
  while ($queue.Count) {
    $cur = $queue[0]; $queue = $queue[1..($queue.Count)]
    $kids = $all | Where-Object { $_.ParentProcessId -eq $cur } | ForEach-Object { $_.ProcessId }
    foreach ($k in $kids) { if ($ids -notcontains $k) { $ids += $k; $queue += $k } }
  }
  $ids
}

$sw = [Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $Exe -PassThru
# Arranque: hasta que la ventana principal tiene título.
while ($sw.Elapsed.TotalSeconds -lt 20) {
  $p.Refresh()
  if ($p.MainWindowHandle -ne 0) { break }
  Start-Sleep -Milliseconds 50
}
$startMs = [int]$sw.Elapsed.TotalMilliseconds
Start-Sleep -Seconds 8   # deja que la interfaz termine de pintar

$ids = Tree-Pids $p.Id
$cpu0 = ($ids | ForEach-Object { (Get-Process -Id $_ -ErrorAction SilentlyContinue).TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
Start-Sleep -Seconds $IdleSeconds
$ids = Tree-Pids $p.Id
$procs = $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
$cpu1 = ($procs | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
$ramMb = [math]::Round((($procs | Measure-Object -Property WorkingSet64 -Sum).Sum) / 1MB, 1)
$privMb = [math]::Round((($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
$cpuPct = [math]::Round((($cpu1 - $cpu0) / $IdleSeconds / [Environment]::ProcessorCount) * 100, 2)

[pscustomobject]@{
  Juegos            = $Games
  ArranqueMs        = $startMs
  Procesos          = $procs.Count
  RamTotalMB        = $ramMb
  PrivadaTotalMB    = $privMb
  CpuReposoPorc     = $cpuPct
  Objetivos         = "arranque < 1500 ms, RAM < 150 MB, CPU ~ 0 %"
} | Format-List

Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
