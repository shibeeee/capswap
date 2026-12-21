; Run with:  AutoHotkey64.exe /ErrorStdOut tests\test.ahk | more
; Checks the file format, then presses real keys into a fake game window.
; Leave the keyboard and mouse alone while it runs (about ten seconds).

#Requires AutoHotkey v2.0
#Include ..\Remap.ahk

global Failed := 0, Passed := 0, Got := ""

OnError(Crash)
SetTimer(() => (Say("FAIL  timed out"), ExitApp(1)), -60000)
A_HotkeyInterval := 0
App.Toasts := false
App.ProfileDir := A_Temp "\remap-test-" A_TickCount
App.IniFile := App.ProfileDir "\Remap.ini"

FileFormat()
Files()
Rules()
Keys()

DirDelete(App.ProfileDir, true)
Say(Passed " passed, " Failed " failed")
ExitApp(Failed ? 1 : 0)

;-----------------------------------------------------------------------------
FileFormat() {
    repo := RegExReplace(A_ScriptDir, "\\[^\\]+$") "\profiles\"
    count := 0
    loop files, repo "*.ini"
        count += 1
    starters := StarterProfiles()
    Same("same number of starters and files", starters.Count, count)
    for name, text in starters {
        file := FileRead(repo name, "UTF-8")
        Same("starter matches " name, Lf(text), Lf(file))
        Same("saving leaves it alone: " name, Lf(FormatProfile(ParseProfile(file))), Lf(file))
        for b in ParseProfile(file).Keys
            Same("known key in " name ": " b.From, BindingProblem(b), "")
    }

    b := ParseBinding("e", "RButton, TURBO 80, pass, off")
    Same("options", b.To " " b.Mode " " b.Interval " " b.Pass " " b.Enabled, "RButton turbo 80 1 0")
    Same("turbo has a floor", ParseBinding("e", "x, turbo 1").Interval, 20)
    Same("empty target blocks", ParseBinding("e", "").To, "none")
    Same("old 'block' option is still accepted", ParseBinding("e", "RButton, block").To, "RButton")

    p := NewProfile("Odd keys")
    for key in [";", "=", ",", "[", "+", "]", "'", "\", "``", "Ctrl++"]
        p.Keys.Push(NewBinding(StrLen(key) = 1 ? key : "x", key))
    back := ParseProfile(FormatProfile(p))
    for i, b in p.Keys
        Same("survives a save: " b.To, back.Keys[i].From back.Keys[i].To, b.From b.To)

    p := ParseProfile("; top`n[profile]`nname = A`n[keys]`n; why`ne = x `; note`n; end")
    Same("comments kept", Lf(FormatProfile(p)), "; top`n`n[profile]`nname        = A`ndescription =`n"
        . "enabled     = no`nmatch       =`n`n[keys]`n; why`ne = x                    `; note`n; end`n")
    Same("junk does not crash", ParseProfile("===`n[`n]`n[keys]`n= x`nfoo").Keys.Length, 0)
    Same("typed text stays on one line", CleanText("a; b`r`n[keys]"), "a, b, [keys]")
}

Files() {
    EnsureProfiles()
    LoadProfiles()
    Same("starters are written", App.Profiles.Length, StarterProfiles().Count)
    a := NewProfile("Hotline Miami"), b := NewProfile("a/b: c?")
    SaveProfile(a), SaveProfile(b)
    Same("a second profile gets its own file", RegExReplace(a.File, ".*\\"), "hotline-miami-2.ini")
    Same("odd names make a safe file", RegExReplace(b.File, ".*\\"), "a-b-c.ini")
    Same("nothing left behind", FileExist(App.ProfileDir "\*.tmp"), "")
}

Rules() {
    real := "LButton RButton MButton XButton1 XButton2 WheelUp WheelLeft Volume_Mute Volume_Up Media_Next"
        . " Media_Play_Pause Browser_Back Launch_Mail Launch_App1 NumpadEnter Numpad0 NumpadAdd NumpadIns"
        . " PrintScreen Pause CtrlBreak AppsKey Help F1 F13 F24 LWin Ctrl LControl LCtrl RShift Alt Tab Space"
        . " Backspace Delete Insert Home PgUp Up CapsLock NumLock ScrollLock Escape Esc Enter vkE8 sc029 a 1 ``"
    for key in StrSplit(real, " ")
        Same("real key: " key, KeyExists(key), true)
    for key in ["", "RButon", "nope", "Joy1"]
        Same("not a key: " key, KeyExists(key), false)

    Same("wildcard", WildcardMatch("HotlineGL.exe", "hotline*.exe"), true)
    Same("wildcard is anchored", WildcardMatch("NotHotline.exe", "hotline*.exe"), false)
    Same("dots are dots", WildcardMatch("abcXexe", "abc.exe"), false)
    Same("exact exe", ProfileMatches({ Match: ["game.exe"] }, "GAME.EXE", ""), true)
    Same("window title", ProfileMatches({ Match: ["miami"] }, "x.exe", "Hotline Miami"), true)
    Same("no list means everywhere", ProfileMatches({ Match: [] }, "", ""), true)

    all := ParseProfile("[profile]`nname=All`nenabled=yes`n[keys]`ne = a")
    one := ParseProfile("[profile]`nname=One`nenabled=yes`nmatch=x.exe`n[keys]`ne = b`nnope = c")
    App.Profiles := [all, one]
    Same("conflict is explained", Conflict(all, all.Keys[1]), "One wins in x.exe")
    Same("the winner has no warning", Conflict(one, one.Keys[1]), "")
    Same("unknown key is explained", Conflict(one, one.Keys[2]), "unknown key: nope")
}

Keys() {
    global Got
    InstallKeybdHook()
    InstallMouseHook()
    game := Gui("+AlwaysOnTop", "Remap test game")
    other := Gui("+AlwaysOnTop", "Something else")
    game.Show("x50 y50 w300 h200")
    names := Map(0x100, "+", 0x101, "-", 0x104, "+", 0x105, "-", 0x201, "+L", 0x202, "-L", 0x203, "+L"
        , 0x204, "+R", 0x205, "-R", 0x206, "+R", 0x207, "+M", 0x208, "-M", 0x20A, "wheel")
    for msg in names
        OnMessage(msg, Heard)

    App.Profiles := [ParseProfile("[profile]`nname=Global`nenabled=yes`n[keys]`ne = z`nk = j"), ParseProfile("
    (
    [profile]
    name = Test
    enabled = yes
    match = Remap test game
    [keys]
    e = RButton
    t = LButton, tap
    g = MButton, toggle
    y = LButton, turbo 50
    u = b
    i = b
    p = q, pass
    n = none
    o = x, off
    Semicolon = Ctrl+x
    WheelDown = r
    )")]
    SetTimer(Watchdog, 250)
    Focus(game)

    Press("hold", "{e down}|{e up}", "+R -R")
    Press("tap", "{t}", "+L -L")
    Press("toggle on and off", "{g}|{g}", "+M -M")
    Press("held key repeats", "{u down}|{u down}|{u up}", "+b +b -b")
    Press("two keys share a target", "{u down}|{i down}|{u up}|{i up}", "+b -b")
    Press("pass", "{p}", "+p +q -p -q")
    Press("none", "{n}", "")
    Press("off", "{o}", "+o -o")
    Press("combo", "{;}", "+Control +x -x -Control")
    Press("wheel", "{WheelDown}", "+r -r")
    Press("other keys untouched", "{w}", "+w -w")
    Press("global profile fills in", "{k}", "+j -j")

    Got := ""
    Tap("{y down}"), Sleep(400), Tap("{y up}"), Sleep(100)
    StrReplace(Got, "+L", , , &downs), StrReplace(Got, "-L", , , &ups)
    Same("turbo repeats and lets go", downs >= 4 && downs = ups, true)

    Got := ""
    loop 60
        Tap("{u down}{u up}{e down}{e up}")
    Sleep(300)
    Same("mashing leaks nothing", RegExMatch(Got, "[+-][eu]") = 0, true)

    Got := ""
    Tap("{g}{e down}"), Sleep(60)
    Focus(other)
    Same("tabbing away lets go of everything", App.Held.Count + App.Down.Count + App.Latched.Count, 0)
    Tap("{e up}")
    Press("elsewhere the global one applies", "{e}", "+z -z")

    Focus(game)
    ToggleEnabled()
    Press("switched off", "{e}", "+e -e")
    ToggleEnabled()
    Press("switched on again", "{e}", "+R -R")
    game.Destroy(), other.Destroy()

    Heard(w, l, msg, hwnd) {
        global Got
        key := msg < 0x200 ? GetKeyName(Format("vk{:x}", w)) : ""
        Got .= names[msg] key " "
        return 0
    }
}

Focus(g) {
    g.Show()
    WinActivate(g.Hwnd)
    WinWaitActive(g.Hwnd, , 3)
    WinGetPos(&x, &y, &w, &h, g.Hwnd)
    CoordMode("Mouse", "Screen")
    MouseMove(x + w // 2, y + h // 2, 0)
    Sleep(400)
}

; Sent at level 1, so hotkeys treat it like a key press from a person.
Tap(keys) {
    SendLevel(1)
    SetKeyDelay(-1, -1)
    SendEvent("{Blind}" keys)
    SendLevel(0)
}

Press(what, steps, want) {
    global Got
    Got := ""
    for step in StrSplit(steps, "|") {
        Tap(step)
        Sleep(60)
    }
    Sleep(60)
    Same(what, Trim(Got), want)
}

Same(what, got, want) {
    global Passed, Failed
    if (got == want) {
        Passed += 1
        return
    }
    Failed += 1
    Say("FAIL  " what "`n   want: " want "`n   got:  " got)
}

Lf(text) {
    return StrReplace(text, "`r")
}

Crash(err, *) {
    Say("CRASH " err.Message " (" err.Extra ") at " err.File ":" err.Line)
    ExitApp(2)
}

Say(text) {
    FileAppend(text "`n", "*", "UTF-8")
}
