# Mede memória privada e CPU do app, somando os processos do WebView2 que ele criou.
# Uso: pwsh scripts/medir-consumo.ps1 -Rotulo "bandeja" -Segundos 20
param([string]$Rotulo = 'agora', [int]$Segundos = 20)

$app = Get-Process deck-app -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $app) { Write-Error 'O app não está aberto.'; exit 1 }

function Get-AppTree([int]$Root) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $ids = [System.Collections.Generic.List[int]]::new(); $ids.Add($Root)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($p in $all) {
            if ($p.ParentProcessId -eq $ids[$i] -and -not $ids.Contains([int]$p.ProcessId)) { $ids.Add([int]$p.ProcessId) }
        }
    }
    # Só o app e o WebView2: programas abertos pelas teclas também são filhos.
    Get-Process -Id $ids -ErrorAction SilentlyContinue | Where-Object { $_.Id -eq $Root -or $_.Name -eq 'msedgewebview2' }
}

$antes = (Get-AppTree $app.Id | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
Start-Sleep -Seconds $Segundos
$procs = @(Get-AppTree $app.Id)
$depois = ($procs | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
$nucleo = $procs | Where-Object Id -eq $app.Id

[pscustomobject]@{
    Situacao   = $Rotulo
    Processos  = $procs.Count
    NucleoMB   = [math]::Round($nucleo.PrivateMemorySize64 / 1MB, 1)
    TotalMB    = [math]::Round(($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB, 1)
    CpuPct     = [math]::Round(100 * ($depois - $antes) / $Segundos / [Environment]::ProcessorCount, 3)
}
