# Takes the pictures used in the README.
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot\input.ps1"
[void](New-Item -ItemType Directory -Force $Out)

$files = @{ 'settings.ini' = "[settings]`ntheme = light" }
foreach ($file in Get-ChildItem "$PSScriptRoot\..\profiles\*.ini") {
    $text = Get-Content -Raw $file
    if ($file.Name -eq 'trackpad-gaming.ini') {
        $text = $text -replace 'enabled     = no', 'enabled     = yes' -replace 'match       =', 'match       = game.exe'
    }
    $files["profiles\$($file.Name)"] = $text
}
$app = Start-Capswap $Exe $files
try {
    $window = [Input]::FindWindow($null, 'Capswap')
    [Input]::Front($window)
    Start-Sleep 1
    [Input]::Picture($window, "$Out\window.png")
    [Input]::Click($window, 300, 182)
    [Input]::Picture($window, "$Out\edit-key.png")
    [Input]::Press('Escape', 40)
    [Input]::Click($window, 710, 98)
    Start-Sleep 1
    [Input]::Picture($window, "$Out\choose-apps.png")
    [Input]::Press('Escape', 40)
    [Input]::Click($window, 60, 535)
    [Input]::Picture($window, "$Out\settings.png")
    [Input]::Click($window, 795, 145)
    [Input]::Click($window, 60, 220)
    [Input]::Picture($window, "$Out\window-dark.png")
} finally {
    if (!$app.HasExited) { $app.Kill() }
}
