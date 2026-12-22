# Runs Capswap, presses real keys, and checks what a game would get.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
$env:CAPSWAP_TRACE = "$env:RUNNER_TEMP\trace.txt"
. "$PSScriptRoot\input.ps1"

$app = Start-Capswap $Exe @{ 'profiles\test.ini' = @'
[profile]
name = Test
enabled = yes
match = Pretend game

[keys]
e = RButton
t = j, tap
y = k, toggle
u = m, repeat 50
c = Ctrl+x
z = none
p = o, pass
RButton = n
WheelUp = h
Up = w
'@ } '--background'

$script:failed = 0
function Check($Name, $Got, $Want) {
    if ($Got -ceq $Want) { "ok    $Name" } else { $script:failed++; "FAIL  $Name`n      got  $Got`n      want $Want" }
}

$game = [Game]::Open('Pretend game', 20)
$other = [Game]::Open('Something else', 400)
function Use($Window) { [Input]::Click($Window.Window, 150, 90); [void]$game.Read(); [void]$other.Read() }
function Press($Key, $Hold = 60) { [Input]::Press($Key, $Hold); $game.Read() }

try {
    Use $game
    Check 'hold' (Press E) '+Right -Right'
    Check 'tap' (Press T 200) '+J -J'
    Check 'toggle on' (Press Y) '+K'
    Check 'toggle off' (Press Y) '-K'
    $repeats = ([regex]::Matches((Press U 400), '\+M -M')).Count
    Check 'repeat' ($repeats -ge 5 -and $repeats -le 10) $true
    Check 'combination' (Press C) '+ControlKey +X -X -ControlKey'
    Check 'nothing' (Press Z) ''
    Check 'also send the original' (Press P) '+O +P -O -P'
    Check 'arrow' (Press Up) '+W -W'
    Check 'other keys are left alone' (Press A) '+A -A'
    [Input]::Mouse(8, 0); Start-Sleep -Milliseconds 40; [Input]::Mouse(16, 0)
    Check 'mouse button' $game.Read() '+N -N'
    [Input]::Mouse(0x800, 120)
    Check 'wheel up' $game.Read() '+H -H'
    [Input]::Mouse(0x800, -120)
    Check 'wheel down is left alone' $game.Read() 'Wheel'

    foreach ($i in 1..500) { [Input]::Press('E', 1); [Input]::Press('A', 1) }
    $all = $game.Read() -split ' '
    for ($n = 0; $n -lt $all.Count; $n++) { if ($all[$n] -like '?E') { "      leak at $n of $($all.Count): $($all[[Math]::Max(0,$n-5)..($n+5)])" } }
    Check 'mashing: right clicks' @($all -eq '+Right').Count 500
    Check 'mashing: other keys' @($all -eq '-A').Count 500
    Check 'mashing: leaks' @($all -like '?E').Count 0

    [void](Press Y)
    [Input]::Click($other.Window, 150, 90)
    Start-Sleep -Milliseconds 300
    Check 'let go when you leave' ([Input]::IsDown('K')) $false
    [void]$other.Read()
    [Input]::Press('E', 60)
    Check 'other apps are left alone' $other.Read() '+E -E'

    Use $game
    Check 'the shortcut is not sent' (Press F8) ''
    Check 'off' (Press E) '+E -E'
    [void](Press F8)
    Check 'on again' (Press E) '+Right -Right'

    Check 'starts hidden' ([Input]::IsOpen('Capswap')) $false
    [void](Press F9)
    Start-Sleep 1
    Check 'F9 opens the window' ([Input]::IsOpen('Capswap')) $true
    Check 'and brings it to the front' ([Input]::GetForegroundWindow() -eq [Input]::FindWindow($null, 'Capswap')) $true
    $second = Start-Process $app.Path -PassThru
    Check 'only one copy runs' $second.WaitForExit(5000) $true
    Check 'the first copy is still there' $app.HasExited $false
} finally {
    if (!$app.HasExited) { $app.Kill() }
}
"trace:"; Get-Content $env:CAPSWAP_TRACE | ForEach-Object { "trace $_" }
if ($script:failed) { "$script:failed failed"; exit 1 }
