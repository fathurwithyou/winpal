$ErrorActionPreference = "Stop"

$proc = Get-Process -Name "Microsoft.CmdPal.UI" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($proc) {
    $path = $proc.Path
    Stop-Process -Name "Microsoft.CmdPal.UI" -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
    Start-Process -FilePath $path | Out-Null
    Write-Host "[OK] Reloaded Microsoft.CmdPal.UI ($path)" -ForegroundColor Green
} else {
    Write-Host "[INFO] Microsoft.CmdPal.UI is not currently running." -ForegroundColor Yellow
}
