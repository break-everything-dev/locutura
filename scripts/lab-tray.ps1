param([string]$Pictures)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type -Namespace Lab -Name Mouse -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, System.IntPtr e);'
function Click($x, $y, $right = $false) {
    [Lab.Mouse]::SetCursorPos($x, $y) | Out-Null; Start-Sleep -Milliseconds 200
    if ($right) { [Lab.Mouse]::mouse_event(8,0,0,0,0); [Lab.Mouse]::mouse_event(16,0,0,0,0) } else { [Lab.Mouse]::mouse_event(2,0,0,0,0); [Lab.Mouse]::mouse_event(4,0,0,0,0) }
    Start-Sleep -Seconds 2
}
function Photo($name) { powershell -NoProfile -ExecutionPolicy Bypass -File scripts\photograph-desktop.ps1 "$Pictures\$name.png" }
$A = [Windows.Automation.AutomationElement]
function Named($pattern) {
    $A::RootElement.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match $pattern } | ForEach-Object {
        $r = $_.Current.BoundingRectangle; [pscustomobject]@{ Name = $_.Current.Name; Type = $_.Current.ControlType.ProgrammaticName; Class = $_.Current.ClassName; X = [int]($r.X + $r.Width / 2); Y = [int]($r.Y + $r.Height / 2); Off = $_.Current.IsOffscreen } }
}
$env:LOCUTURA_HOME = "$PWD\labhome"; New-Item -ItemType Directory -Force labhome | Out-Null
$folder = (Get-ChildItem -Recurse -Filter locutura-window.exe target\debug | Sort-Object LastWriteTime | Select-Object -Last 1)
'window: ' + $folder.FullName
Start-Process target\debug\locutura.exe -ArgumentList 'service','--silent' -WindowStyle Hidden
Start-Sleep -Seconds 2; (New-Object -ComObject Shell.Application).MinimizeAll()
$w = Start-Process target\debug\locutura-window.exe -PassThru
Start-Sleep -Seconds 8
'--- what a screen reader finds in the window'
$c = New-Object Windows.Automation.PropertyCondition($A::ProcessIdProperty, $w.Id)
$top = $A::RootElement.FindFirst('Children', $c)
$top.FindAll('Descendants', [Windows.Automation.Condition]::TrueCondition) | ForEach-Object { '{0,-28} {1}' -f $_.Current.ControlType.ProgrammaticName, $_.Current.Name }
Click 1517 100; Photo 'tray-1-farewell'
Named '^(Close|Understood|All right|OK|Got it|Close the window|Quit).*' | Format-Table | Out-String -Width 200
[System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Seconds 2; Photo 'tray-2-closed'
$arrow = Named 'hidden icons' | Select-Object -First 1; $arrow | Format-Table | Out-String
Click $arrow.X $arrow.Y; Photo 'tray-3-arrow'
$icon = Named '^Locutura' | Where-Object { $_.Y -gt 700 -and $_.X -gt 1200 } | Select-Object -First 1; $icon | Format-Table | Out-String -Width 200
if ($icon) {
    Click $icon.X $icon.Y $true; Photo 'tray-4-menu'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep -Seconds 1
    $icon = Named '^Locutura' | Where-Object { $_.Y -gt 700 -and $_.X -gt 1200 } | Select-Object -First 1
    if (-not $icon) { Click $arrow.X $arrow.Y; $icon = Named '^Locutura' | Where-Object { $_.Y -gt 700 -and $_.X -gt 1200 } | Select-Object -First 1 }
    Click $icon.X $icon.Y; Start-Sleep -Seconds 2; Photo 'tray-5-clicked'
}
Get-Process locutura* | Format-Table Id, ProcessName, MainWindowTitle, MainWindowHandle
target\debug\locutura.exe quit; Stop-Process -Id $w.Id -ErrorAction SilentlyContinue
