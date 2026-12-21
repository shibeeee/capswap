; Saves pictures of the real windows, for the README and to check the layout.
; Run with:  AutoHotkey64.exe tests\screenshots.ahk C:\folder\for\pictures

#Requires AutoHotkey v2.0
#Include ..\Remap.ahk

OnError((err, *) => (FileAppend("CRASH " err.Message " line " err.Line "`n", "*"), ExitApp(2)))
SetTimer(() => ExitApp(1), -60000)
out := A_Args[1]
DirCreate(out)
App.ProfileDir := A_Temp "\remap-shots-" A_TickCount
App.IniFile := App.ProfileDir "\Remap.ini"
EnsureProfiles()
LoadProfiles()

backdrop := Gui("-Caption +ToolWindow")
backdrop.BackColor := "FFFFFF"
backdrop.Show("x0 y0 w" A_ScreenWidth " h" A_ScreenHeight)

Refresh(true)
ShowMain()
Shoot(App.Win.Hwnd, "window")

for p in App.Profiles {
    if (p.Name = "Hotline Miami")
        game := p
}
Dialog("Edit key", "edit-key", () => EditBinding(App.Win, game, game.Keys[1]))
Dialog("Choose programs", "choose-programs", () => ChoosePrograms(App.Win, game.Match))
Dialog("Options", "options", () => ShowOptions(App.Win))

DirDelete(App.ProfileDir, true)
ExitApp(0)

; Dialogs wait to be answered, so the picture is taken from a timer.
Dialog(title, name, open) {
    SetTimer(Take, -500)
    open()

    Take() {
        hwnd := WinWaitActive(title " ahk_class AutoHotkeyGUI", , 5)
        Shoot(hwnd, name)
        Send("{Escape}")
    }
}

Shoot(hwnd, name) {
    MouseMove(0, 0, 0)
    Sleep(700)
    RunWait('pwsh -NoProfile -File "' A_ScriptDir '\capture.ps1" ' hwnd ' "' out '\' name '.png"', , "Hide")
    FileAppend(name (FileExist(out "\" name ".png") ? " saved" : " MISSING") "`n", "*")
}
