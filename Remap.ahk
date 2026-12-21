;=============================================================================
;  Remap: press one key, your program receives another.
;
;  1. Install AutoHotkey v2 from https://www.autohotkey.com/
;  2. Double click this file.
;  3. F9 opens the window. F8 turns remapping on and off.
;
;  Remaps live in the "profiles" folder as small text files. Each profile
;  lists the programs it works in, and does nothing anywhere else.
;  The README explains the file format.
;
;  Licensed under the GPL-3.0.
;=============================================================================

#Requires AutoHotkey v2.0
#SingleInstance Force
#UseHook true

class App {
    static Name       := "Remap"
    static Ver        := "2.1"
    static ProfileDir := A_ScriptDir "\profiles"
    static IniFile    := A_ScriptDir "\Remap.ini"

    static Enabled    := true
    static SendWith   := "Event"
    static Toasts     := true
    static ToggleHk   := "F8"
    static WindowHk   := "F9"

    static Profiles   := []         ; everything in the profiles folder
    static Live       := Map()      ; source key -> binding, for the focused program
    static LiveSig    := ""         ; which profiles Live was built from
    static Down       := Map()      ; source key -> what it is holding right now
    static Latched    := Map()      ; toggles that are switched on
    static Held       := Map()      ; target key -> how many sources hold it

    static GlobalReg  := []         ; the F8 / F9 style hotkeys in use
    static Paused     := 0          ; above zero while a key is being captured
    static Modal      := 0          ; above zero while a dialog is open
    static DiskSig    := ""         ; spots profile files edited in a text editor
    static Win        := ""
    static RefreshWin := ""         ; redraws the window, when it is open
    static Status     := ""
}

; Lets the tests include this file without starting it.
if (A_LineFile = A_ScriptFullPath)
    Main()

Main() {
    InstallKeybdHook()
    InstallMouseHook()
    KeyHistory(0)
    ListLines(false)
    Persistent()
    try ProcessSetPriority("High")
    ; Mashing keys in a game is normal, so no "71 hotkeys received" warning.
    A_HotkeyInterval := 0

    firstRun := !FileExist(App.IniFile)
    LoadSettings()
    EnsureProfiles()
    LoadProfiles()
    BuildTray()
    RegisterGlobal()
    OnExit((*) => ReleaseAll())

    ; Windows announces focus changes, the timer is there in case it is missed.
    static onFocus := CallbackCreate((*) => Refresh(), , 7)
    DllCall("SetWinEventHook", "UInt", 3, "UInt", 3, "Ptr", 0, "Ptr", onFocus
        , "UInt", 0, "UInt", 0, "UInt", 0, "Ptr")
    SetTimer(Watchdog, 250)
    SetTimer(WatchFolder, 2000)
    Refresh(true)
    if firstRun
        ShowMain()
}

;=============================================================================
;  Settings
;=============================================================================
LoadSettings() {
    f := App.IniFile
    if !FileExist(f) {
        SaveSettings()
        return
    }
    App.Enabled  := IniRead(f, "Remap", "Enabled", "1") = "1"
    App.SendWith := IniRead(f, "Remap", "SendWith", "Event") = "Input" ? "Input" : "Event"
    App.Toasts   := IniRead(f, "Remap", "Notifications", "1") = "1"
    App.ToggleHk := IniRead(f, "Remap", "ToggleHotkey", "F8")
    App.WindowHk := IniRead(f, "Remap", "WindowHotkey", "F9")
}

SaveSettings() {
    f := App.IniFile
    try {
        IniWrite(App.Enabled ? 1 : 0, f, "Remap", "Enabled")
        IniWrite(App.SendWith,        f, "Remap", "SendWith")
        IniWrite(App.Toasts ? 1 : 0,  f, "Remap", "Notifications")
        IniWrite(App.ToggleHk,        f, "Remap", "ToggleHotkey")
        IniWrite(App.WindowHk,        f, "Remap", "WindowHotkey")
    } catch as err {
        MsgBox("Could not save your settings.`n`n" err.Message, App.Name, "Icon!")
    }
}

;=============================================================================
;  Profiles
;=============================================================================
NewProfile(name) {
    p := { File: "", Name: name, Desc: "", Enabled: false }
    p.Match := []                   ; empty means every program
    p.Keys  := []
    p.Head  := []                   ; comment lines, kept when the file is saved
    p.Tail  := []
    return p
}

NewBinding(from := "", to := "none") {
    b := { From: from, To: to, Mode: "hold", Interval: 60, Pass: false, Enabled: true, Note: "" }
    b.Above   := []                 ; comment lines above it in the file
    b.Parts   := []                 ; runtime: the keys currently sent down
    b.Pulsing := false              ; runtime: in the middle of a tap
    b.PulseFn := ""
    b.TurboFn := ""
    return b
}

EnsureProfiles() {
    if DirExist(App.ProfileDir)
        return
    try {
        DirCreate(App.ProfileDir)
        for name, text in StarterProfiles()
            WriteFile(App.ProfileDir "\" name, text)
    } catch as err {
        MsgBox("Could not create the profiles folder.`n`n" err.Message, App.Name, "Icon!")
    }
}

LoadProfiles() {
    names := ""
    loop files, App.ProfileDir "\*.ini"
        names .= A_LoopFileName "`n"

    App.Profiles := []
    for name in StrSplit(Sort(names), "`n") {
        if (name = "")
            continue
        path := App.ProfileDir "\" name
        try {
            p := ParseProfile(FileRead(path, "UTF-8"), RegExReplace(name, "i)\.ini$"))
            p.File := path
            App.Profiles.Push(p)
        }
    }
    App.DiskSig := FolderSignature()
}

FolderSignature() {
    sig := ""
    loop files, App.ProfileDir "\*.ini"
        sig .= A_LoopFileName "|" A_LoopFileTimeModified "|" A_LoopFileSize "`n"
    return sig
}

ParseProfile(text, fallbackName := "Profile") {
    p := NewProfile(fallbackName)
    section := ""
    above := []

    for raw in StrSplit(text, "`n", "`r") {
        line := Trim(raw)
        if (line = "" || SubStr(line, 1, 1) = ";") {
            above.Push(line)
            continue
        }
        if RegExMatch(line, "^\[(.+)\]$", &m) {
            section := StrLower(Trim(m[1]))
            if (section = "profile") {
                p.Head := above
                above := []
            }
            continue
        }
        eq := InStr(line, "=")
        if (eq = 0)
            continue
        key  := Trim(SubStr(line, 1, eq - 1))
        rest := Trim(SubStr(line, eq + 1))
        note := ""
        if RegExMatch(rest, "^(.*?)(?:^|\s+);\s*(.*)$", &m) {
            rest := m[1]
            note := m[2]
        }

        if (section = "profile") {
            switch key, false {
                case "name":        p.Name := (rest = "") ? p.Name : rest
                case "description": p.Desc := rest
                case "enabled":     p.Enabled := RegExMatch(rest, "i)^(1|yes|true|on)$") > 0
                case "match":       p.Match := SplitList(rest)
            }
        } else if (section = "keys" && key != "") {
            b := ParseBinding(key, rest, note)
            b.Above := above
            above := []
            p.Keys.Push(b)
        }
    }
    p.Tail := above
    ; Blank lines at the edges are layout, not something to preserve.
    for list in [p.Head, p.Tail] {
        while (list.Length > 0 && list[list.Length] = "")
            list.Pop()
    }
    if (p.Keys.Length > 0) {
        first := p.Keys[1].Above
        while (first.Length > 0 && first[1] = "")
            first.RemoveAt(1)
    }
    return p
}

; "RButton, turbo 60, pass, off"
ParseBinding(from, value, note := "") {
    parts := SplitList(value)
    b := NewBinding(TextToKey(from), parts.Length > 0 ? TextToKey(parts[1]) : "none")
    b.Note := note
    for i, opt in parts {
        if (i = 1)
            continue
        if RegExMatch(opt, "i)^turbo\s*(\d*)$", &m) {
            b.Mode := "turbo"
            if (m[1] != "")
                b.Interval := Max(20, Integer(m[1]))
            continue
        }
        switch opt, false {
            case "hold", "tap", "toggle": b.Mode := StrLower(opt)
            case "pass": b.Pass := true
            case "off":  b.Enabled := false
        }
    }
    return b
}

FormatProfile(p) {
    out := ""
    for line in p.Head
        out .= line "`r`n"
    if (p.Head.Length > 0)
        out .= "`r`n"
    out .= "[profile]`r`n"
    out .= "name        = " p.Name "`r`n"
    out .= RTrim("description = " p.Desc) "`r`n"
    out .= "enabled     = " (p.Enabled ? "yes" : "no") "`r`n"
    out .= RTrim("match       = " JoinList(p.Match)) "`r`n`r`n"
    out .= "[keys]`r`n"

    width := 0
    for b in p.Keys
        width := Max(width, StrLen(KeyToText(b.From)))
    for b in p.Keys {
        for line in b.Above
            out .= line "`r`n"
        value := KeyToText(b.To)
        if (b.Mode = "turbo")
            value .= ", turbo " b.Interval
        else if (b.Mode != "hold")
            value .= ", " b.Mode
        value .= (b.Pass ? ", pass" : "") (b.Enabled ? "" : ", off")
        line := Format("{:-" width "} = {}", KeyToText(b.From), value)
        out .= (b.Note = "") ? line : Format("{:-24} `; {}", line, b.Note)
        out .= "`r`n"
    }
    for line in p.Tail
        out .= line "`r`n"
    return out
}

SaveProfile(p) {
    if (p.File = "")
        p.File := UniqueFile(p.Name)
    try {
        WriteFile(p.File, FormatProfile(p))
    } catch as err {
        MsgBox("Could not save '" p.Name "'.`n`n" err.Message, App.Name, "Icon!")
        return false
    }
    App.DiskSig := FolderSignature()
    return true
}

; Written next to the real file and swapped in, so a crash cannot eat a profile.
WriteFile(path, text) {
    tmp := path ".tmp"
    f := FileOpen(tmp, "w", "UTF-8-RAW")
    f.Write(text)
    f.Close()
    FileMove(tmp, path, true)
}

; Never hands back a file that exists: two profiles may share a name.
UniqueFile(name) {
    base := StrLower(RegExReplace(Trim(name), '[\\/:*?"<>|\s]+', "-"))
    base := Trim(base, "-. ")
    if (base = "")
        base := "profile"
    path := App.ProfileDir "\" base ".ini"
    n := 2
    while FileExist(path) {
        path := App.ProfileDir "\" base "-" n ".ini"
        n += 1
    }
    return path
}

; A few keys are also punctuation in the file format, so they get names there.
KeyAliases() {
    static names := Map(";", "Semicolon", "=", "Equals", ",", "Comma", "[", "LeftBracket", "+", "Plus")
    return names
}

KeyToText(key) {
    out := ""
    for part in SplitCombo(key)
        out .= (out = "" ? "" : "+") (KeyAliases().Has(part) ? KeyAliases()[part] : part)
    return out
}

TextToKey(text) {
    out := ""
    for part in SplitCombo(text) {
        for key, name in KeyAliases() {
            if (part = name)
                part := key
        }
        out .= (out = "" ? "" : "+") part
    }
    return out
}

; "Ctrl+Shift+t" -> three keys. A lone "+" is the plus key itself.
SplitCombo(text) {
    text := Trim(text)
    if (StrLen(text) < 2)
        return [text]
    out := []
    if (SubStr(text, -2) = "++") {      ; Ctrl++ is Ctrl and the plus key
        out := SplitCombo(SubStr(text, 1, -2))
        out.Push("+")
        return out
    }
    for part in StrSplit(text, "+", " `t") {
        if (part != "")
            out.Push(part)
    }
    return out
}

;=============================================================================
;  Which remaps are live
;=============================================================================
; Works out what the focused program should have and switches exactly those
; hotkeys on. Everything else is off, so other keys never pass through here.
Refresh(force := false) {
    was := Critical("On")           ; put back after, or dialogs calling us freeze
    try SwitchHotkeys(force)
    finally Critical(was)
}

SwitchHotkeys(force) {
    exe := title := ""
    try exe := WinGetProcessName("A")
    try title := WinGetTitle("A")

    active := []
    sig := ""
    if (App.Enabled && !App.Paused) {
        for scoped in [true, false] {       ; a program's own profile goes first
            for i, p in App.Profiles {
                if (p.Enabled && (p.Match.Length > 0) = scoped && ProfileMatches(p, exe, title)) {
                    active.Push(p)
                    sig .= i ","
                }
            }
        }
    }
    if (!force && sig = App.LiveSig)
        return
    App.LiveSig := sig

    live := Map()
    for p in active {
        for b in p.Keys {
            k := StrLower(b.From)
            if (b.Enabled && !live.Has(k) && BindingProblem(b) = "")
                live[k] := b
        }
    }

    ; Let go of anything whose remap no longer applies here.
    for k in MapKeys(App.Down) {
        if !(live.Has(k) && live[k] = App.Down[k].Binding)
            ReleaseSource(k)
    }
    for id in MapKeys(App.Latched) {
        b := App.Latched[id]
        k := StrLower(b.From)
        if !(live.Has(k) && live[k] = b)
            Unlatch(b)
    }

    for k in App.Live {
        if !live.Has(k) {
            try Hotkey("*" k, "Off")
            try Hotkey("*" k " up", "Off")
        }
    }
    for k in live {
        try Hotkey("*" k, OnKeyDown.Bind(k), "On")
        if !IsWheel(k)
            try Hotkey("*" k " up", OnKeyUp.Bind(k), "On")
    }
    App.Live := live

    names := ""
    for p in active
        names .= (names = "" ? "" : ", ") p.Name
    UpdateStatus(!App.Enabled ? "Off" : names = "" ? "Waiting for one of your programs" : "Active: " names)
}

ProfileMatches(p, exe, title) {
    if (p.Match.Length = 0)
        return true
    for want in p.Match {
        if (SubStr(want, 1, 4) = "ahk_") {
            if WinActive(want)
                return true
        } else if (SubStr(want, -4) = ".exe") {
            if (exe != "" && WildcardMatch(exe, want))
                return true
        } else if InStr(title, want) {
            return true
        }
    }
    return false
}

WildcardMatch(text, pattern) {
    rx := RegExReplace(pattern, "[\\.+^$(){}|\[\]]", "\$0")
    rx := StrReplace(StrReplace(rx, "*", ".*"), "?", ".")
    return RegExMatch(text, "i)^" rx "$") > 0
}

; "" when a remap is usable, otherwise what is wrong with it.
BindingProblem(b) {
    if !KeyExists(b.From)
        return "unknown key: " b.From
    if IsNone(b.To)
        return ""
    for part in SplitCombo(b.To) {
        if !KeyExists(part)
            return "unknown key: " part
    }
    return ""
}

ApplyChanges() {
    ReleaseAll()
    Refresh(true)
}

; Capturing a key needs every hotkey of ours out of the way.
Pause(on) {
    App.Paused += on ? 1 : -1
    Refresh()
    RegisterGlobal()
}

RegisterGlobal() {
    for name in App.GlobalReg
        try Hotkey(name, "Off")
    App.GlobalReg := []
    if App.Paused
        return
    bad := ""
    for item in [[App.ToggleHk, ToggleEnabled], [App.WindowHk, ShowMain]] {
        if (item[1] = "")
            continue
        try {
            Hotkey(item[1], item[2], "On")
            App.GlobalReg.Push(item[1])
        } catch {
            bad .= "`n" item[1]
        }
    }
    if (bad != "")
        MsgBox("AutoHotkey does not recognise this hotkey:`n" bad, App.Name, "Icon!")
}

;=============================================================================
;  Pressing and releasing
;=============================================================================
OnKeyDown(k, *) {
    Critical
    if App.Down.Has(k) {            ; Windows repeats a key while it is held
        RepeatTarget(App.Down[k].Binding)
        return
    }
    if !App.Live.Has(k)
        return
    b := App.Live[k]

    if IsWheel(k) {                 ; a wheel notch is over as soon as it starts
        if b.Pass
            Send("{Blind}{" b.From "}")
        if (b.Mode = "toggle")
            Toggle(b)
        else
            Pulse(b)
        return
    }

    ; Remember if this was a real key press. On screen keyboards and remote
    ; desktops are not, and the watchdog has to leave those alone.
    App.Down[k] := { Binding: b, Physical: GetKeyState(k, "P") }
    if b.Pass
        SendPart(b.From, "DownR")
    switch b.Mode {
        case "tap":    Pulse(b)
        case "toggle": Toggle(b)
        case "turbo":
            b.TurboFn := () => Pulse(b)
            SetTimer(b.TurboFn, b.Interval)
            Pulse(b)
        default:       TargetDown(b)
    }
}

OnKeyUp(k, *) {
    Critical
    ReleaseSource(k)
}

ReleaseSource(k) {
    if !App.Down.Has(k)
        return
    b := App.Down[k].Binding
    App.Down.Delete(k)
    if b.Pass
        SendPart(b.From, "up")
    if IsObject(b.TurboFn) {
        SetTimer(b.TurboFn, 0)
        b.TurboFn := ""
    }
    if (b.Mode = "hold")
        TargetUp(b)
}

Toggle(b) {
    if App.Latched.Has(ObjPtr(b)) {
        Unlatch(b)
        return
    }
    App.Latched[ObjPtr(b)] := b
    TargetDown(b)
}

Unlatch(b) {
    App.Latched.Delete(ObjPtr(b))
    TargetUp(b)
}

; One press. Games look at the keyboard once per frame, so a press that is
; over instantly can be missed: hold it for a couple of frames.
Pulse(b) {
    Critical
    if b.Pulsing
        EndPulse(b)
    TargetDown(b)
    if (b.Parts.Length = 0)
        return
    b.Pulsing := true
    b.PulseFn := () => EndPulse(b)
    SetTimer(b.PulseFn, -(b.Mode = "turbo" ? Min(35, b.Interval // 2) : 35))
}

EndPulse(b) {
    Critical
    if !b.Pulsing
        return
    b.Pulsing := false
    SetTimer(b.PulseFn, 0)
    TargetUp(b)
}

; Two keys may send the same target. It is counted, and only comes back up
; when the last of them lets go.
TargetDown(b) {
    if IsNone(b.To)
        return
    for part in SplitCombo(b.To) {
        if IsWheel(part) {
            Send("{Blind}{" part "}")
            continue
        }
        id := StrLower(part)
        n := App.Held.Has(id) ? App.Held[id] : 0
        App.Held[id] := n + 1
        b.Parts.Push(part)
        if (n = 0)
            SendPart(part, "DownR")
    }
}

TargetUp(b) {
    while (b.Parts.Length > 0) {
        part := b.Parts.Pop()
        id := StrLower(part)
        if !App.Held.Has(id)
            continue
        App.Held[id] -= 1
        if (App.Held[id] < 1) {
            App.Held.Delete(id)
            SendPart(part, "up")
        }
    }
}

; Lets a held key repeat, the way Backspace does. Mouse buttons do not.
RepeatTarget(b) {
    if (b.Mode != "hold" || b.Parts.Length = 0)
        return
    last := b.Parts[b.Parts.Length]
    if !RegExMatch(last, "i)button")
        SendPart(last, "DownR")
}

; {Blind} leaves the modifiers you are holding alone. Event is the default
; because SendInput takes our keyboard hook down while it runs, and keys
; pressed in that moment get past the remap.
SendPart(key, state) {
    if (App.SendWith = "Input")
        SendInput("{Blind}{" key " " state "}")
    else {
        SetKeyDelay(-1, -1)
        SetMouseDelay(-1)
        SendEvent("{Blind}{" key " " state "}")
    }
}

ReleaseAll() {
    was := Critical("On")
    for k in MapKeys(App.Down)
        ReleaseSource(k)
    for id in MapKeys(App.Latched)
        Unlatch(App.Latched[id])
    for p in App.Profiles {
        for b in p.Keys {
            if b.Pulsing
                EndPulse(b)
        }
    }
    Critical(was)
}

; Safety net for a focus change or a key release that never reached us.
Watchdog() {
    Refresh()
    Critical
    for k in MapKeys(App.Down) {
        if (App.Down[k].Physical && !GetKeyState(k, "P"))
            ReleaseSource(k)
    }
}

; Picks up profiles edited by hand, so there is no reload button to remember.
WatchFolder() {
    if (App.Modal || App.Paused || FolderSignature() = App.DiskSig)
        return
    ReleaseAll()
    LoadProfiles()
    ApplyChanges()
    if IsObject(App.RefreshWin)
        App.RefreshWin.Call()
}

ToggleEnabled(*) {
    App.Enabled := !App.Enabled
    ApplyChanges()
    SaveSettings()
    Toast(App.Enabled ? "Remapping on" : "Remapping off")
}

;=============================================================================
;  Helpers
;=============================================================================
MapKeys(m) {
    out := []
    for k in m
        out.Push(k)
    return out
}

SplitList(text) {
    out := []
    for part in StrSplit(text, ",", " `t") {
        if (part != "")
            out.Push(part)
    }
    return out
}

JoinList(list) {
    out := ""
    for item in list
        out .= (out = "" ? "" : ", ") item
    return out
}

; Text typed into the window, made safe for one line of a profile file.
CleanText(text) {
    return Trim(RegExReplace(text, "\s*[;\r\n]+\s*", ", "), " `t,")
}

IsNone(key) {
    return (key = "" || key = "none")
}

IsWheel(key) {
    return RegExMatch(key, "i)^Wheel(Up|Down|Left|Right)$") > 0
}

KeyExists(key) {
    ; By name, because GetKeyVK can return a code for names that do not exist.
    ; Raw codes such as vkE8 are fine even though Windows has no name for them.
    if RegExMatch(key, "i)^(vk[0-9a-f]{1,2}(sc[0-9a-f]{1,3})?|sc[0-9a-f]{1,3})$")
        return true
    return key != "" && !RegExMatch(key, "i)^Joy") && (IsWheel(key) || GetKeyName(key) != "")
}

PrettyKey(key) {
    static names := Map("lbutton", "Left click", "rbutton", "Right click", "mbutton", "Middle click"
        , "xbutton1", "Mouse button 4", "xbutton2", "Mouse button 5", "wheelup", "Wheel up"
        , "wheeldown", "Wheel down", "wheelleft", "Wheel left", "wheelright", "Wheel right"
        , "capslock", "Caps Lock", "lwin", "Left Windows", "rwin", "Right Windows"
        , "lalt", "Left Alt", "ralt", "Right Alt", "lshift", "Left Shift", "rshift", "Right Shift"
        , "lctrl", "Left Ctrl", "rctrl", "Right Ctrl", "lcontrol", "Left Ctrl", "rcontrol", "Right Ctrl"
        , "up", "Up arrow", "down", "Down arrow", "left", "Left arrow", "right", "Right arrow")
    if IsNone(key)
        return "Nothing (blocked)"
    out := ""
    for part in SplitCombo(key) {
        k := StrLower(part)
        nice := names.Has(k) ? names[k] : StrLen(part) = 1 ? StrUpper(part) : part
        out .= (out = "" ? "" : " + ") nice
    }
    return out
}

ModeLabel(b) {
    if !b.Enabled
        return "Off"
    if (b.Mode = "turbo")
        return "Turbo, " b.Interval " ms"
    return StrTitle(b.Mode) (b.Pass ? " + original" : "")
}

ScopeLabel(p) {
    return (p.Match.Length = 0) ? "Every program" : JoinList(p.Match)
}

; Explains a remap that is ticked but will not do what it says.
Conflict(p, b) {
    if (problem := BindingProblem(b))
        return problem
    if (!b.Enabled || !p.Enabled)
        return ""
    before := true
    for q in App.Profiles {
        if (q = p) {
            before := false
            continue
        }
        if (!q.Enabled || !HasSource(q, b.From))
            continue
        if (q.Match.Length = 0) {
            if (p.Match.Length = 0 && before)
                return q.Name " already uses this key"
        } else if (p.Match.Length = 0) {
            return q.Name " wins in " JoinList(q.Match)
        } else if (before && SharesProgram(p, q)) {
            return q.Name " already uses this key"
        }
    }
    return ""
}

HasSource(p, key, except := "") {
    for b in p.Keys {
        if (b.Enabled && b.From = key && !(IsObject(except) && b = except))
            return true
    }
    return false
}

SharesProgram(p, q) {
    for a in p.Match {
        for c in q.Match {
            if (a = c)
                return true
        }
    }
    return false
}

Toast(text) {
    if !App.Toasts
        return
    ToolTip(text)
    SetTimer(() => ToolTip(), -1200)
}

;=============================================================================
;  Tray
;=============================================================================
BuildTray() {
    A_IconTip := App.Name
    tray := A_TrayMenu
    tray.Delete()
    tray.Add("Open Remap", ShowMain)
    tray.Add("Remapping on", ToggleEnabled)
    tray.Add()
    tray.Add("Open profiles folder", (*) => Run('explorer.exe "' App.ProfileDir '"'))
    tray.Add("Exit", (*) => ExitApp())
    tray.Default := "Open Remap"
    tray.ClickCount := 1
}

UpdateStatus(text) {
    if (text = App.Status)
        return
    App.Status := text
    A_IconTip := SubStr(App.Name "`n" text, 1, 120)
    try {
        if App.Enabled
            A_TrayMenu.Check("Remapping on")
        else
            A_TrayMenu.Uncheck("Remapping on")
        TraySetIcon(A_AhkPath, App.Enabled ? 1 : 3, true)
    }
    if IsObject(App.Win) {
        App.Win["Status"].Text := text
        App.Win["Master"].Value := App.Enabled
    }
}

;=============================================================================
;  Main window
;=============================================================================
ShowMain(*) {
    if IsObject(App.Win) {
        App.Win.Show()
        return
    }
    filling := false                ; true while we change the list ourselves
    shown := ""                     ; file of the profile on the right

    g := Gui("-MaximizeBox", App.Name " " App.Ver)
    g.MarginX := 16
    g.MarginY := 14
    g.SetFont("s10", "Segoe UI")

    g.AddCheckbox("xm ym w240 h24 vMaster", "Remapping on (" App.ToggleHk ")").OnEvent("Click", ToggleEnabled)
    g.AddText("x292 yp w568 h24 +0x200 Right c606060 vStatus", App.Status)

    ; Profiles on the left.
    plv := g.AddListView("xm y+12 w260 h330 Checked -Multi -Hdr vProfiles", ["Profile"])
    plv.OnEvent("ItemCheck", ProfileTicked)
    plv.OnEvent("ItemSelect", (lv, row, on) => (on && !filling) ? ShowProfile() : "")
    plv.OnEvent("DoubleClick", (*) => EditDetails())
    g.AddButton("xm y+10 w82 h30", "New").OnEvent("Click", (*) => AddProfile())
    g.AddButton("x+7 yp w82 h30", "Copy").OnEvent("Click", (*) => CopyProfile())
    g.AddButton("x+7 yp w82 h30", "Delete").OnEvent("Click", (*) => DeleteProfile())

    ; The selected profile on the right.
    g.SetFont("s13 w600")
    g.AddText("x292 y50 w464 h26 vTitle")
    g.SetFont("s10 w400")
    g.AddButton("x764 yp-2 w96 h30", "Details").OnEvent("Click", (*) => EditDetails())
    g.AddText("x292 y80 w568 h20 c606060 vDesc")
    g.AddText("x292 y110 w66 h30 +0x200", "Works in")
    g.AddText("x+4 yp w350 h30 +0x200 +0x4000 vScope")
    g.AddButton("x724 yp w136 h30", "Choose programs").OnEvent("Click", (*) => EditScope())

    klv := g.AddListView("x292 y150 w568 h230 -Multi vKeys", ["You press", "Program gets", "How", "Note"])
    klv.OnEvent("DoubleClick", (*) => EditKey())
    g.AddButton("x292 y390 w96 h30", "Add key").OnEvent("Click", (*) => AddKey())
    g.AddButton("x+7 yp w82 h30", "Edit").OnEvent("Click", (*) => EditKey())
    g.AddButton("x+7 yp w82 h30", "On / off").OnEvent("Click", (*) => ToggleKey())
    g.AddButton("x+7 yp w82 h30", "Remove").OnEvent("Click", (*) => RemoveKey())

    g.AddText("xm y436 w844 h1 +0x10")
    g.AddButton("xm y448 w96 h30", "Options").OnEvent("Click", (*) => ShowOptions(g))
    g.AddButton("x+7 yp w96 h30", "Help").OnEvent("Click", (*) => ShowHelp(g))
    g.AddButton("x764 yp w96 h30", "Close").OnEvent("Click", (*) => CloseMain())

    g.OnEvent("Close", (*) => CloseMain())
    g.OnEvent("Escape", (*) => CloseMain())

    g["Master"].Value := App.Enabled
    App.Win := g
    App.RefreshWin := () => FillProfiles()

    ; Start on the first profile that is doing something.
    start := 1
    for i, p in App.Profiles {
        if p.Enabled {
            start := i
            break
        }
    }
    FillProfiles(start)
    g.Show()
    plv.Focus()
    return

    FillProfiles(row := 0) {
        if (row = 0) {
            row := plv.GetNext()
            for i, p in App.Profiles {      ; stay on it if the list has moved
                if (p.File = shown)
                    row := i
            }
        }
        filling := true
        plv.Opt("-Redraw")
        plv.Delete()
        for p in App.Profiles
            plv.Add(p.Enabled ? "Check" : "", p.Name)
        plv.ModifyCol(1, 234)
        row := Max(1, Min(row, App.Profiles.Length))
        if (App.Profiles.Length > 0)
            plv.Modify(row, "Select Focus Vis")
        plv.Opt("+Redraw")
        filling := false
        ShowProfile()
    }

    Current() {
        row := plv.GetNext()
        return (row > 0 && row <= App.Profiles.Length) ? App.Profiles[row] : ""
    }

    ShowProfile(keyRow := 0) {
        p := Current()
        klv.Opt("-Redraw")
        klv.Delete()
        shown := IsObject(p) ? p.File : ""
        if IsObject(p) {
            g["Title"].Text := StrReplace(p.Name, "&", "&&")
            g["Desc"].Text := StrReplace(p.Desc, "&", "&&")
            g["Scope"].Text := StrReplace(ScopeLabel(p), "&", "&&")
            for b in p.Keys {
                warn := Conflict(p, b)
                klv.Add("", PrettyKey(b.From), PrettyKey(b.To), ModeLabel(b), warn = "" ? b.Note : "! " warn)
            }
        } else {
            g["Title"].Text := "No profiles yet"
            g["Desc"].Text := "Press New to make one."
            g["Scope"].Text := ""
        }
        for i, w in [124, 140, 100, 182]
            klv.ModifyCol(i, w)
        if (keyRow > 0)
            klv.Modify(keyRow, "Select Focus Vis")
        klv.Opt("+Redraw")
    }

    Changed(p, keyRow := 0) {
        SaveProfile(p)
        ApplyChanges()
        ShowProfile(keyRow)
    }

    ProfileTicked(lv, row, on) {
        if (filling || row > App.Profiles.Length)
            return
        p := App.Profiles[row]
        p.Enabled := on ? true : false
        lv.Modify(row, "Select Focus")
        Changed(p)
    }

    AddProfile() {
        p := NewProfile("")
        p.Enabled := true
        if EditProfile(g, p, "New profile")
            InsertProfile(p)
    }

    CopyProfile() {
        if !IsObject(p := Current())
            return
        c := ParseProfile(FormatProfile(p))
        c.Name := p.Name " copy"
        c.Enabled := false
        if EditProfile(g, c, "Copy profile")
            InsertProfile(c)
    }

    InsertProfile(p) {
        if !SaveProfile(p)
            return
        App.Profiles.Push(p)
        ApplyChanges()
        FillProfiles(App.Profiles.Length)
    }

    DeleteProfile() {
        if !IsObject(p := Current())
            return
        if (MsgBox("Move '" p.Name "' to the Recycle Bin?", App.Name, "YesNo Icon? Owner" g.Hwnd) != "Yes")
            return
        try {
            if FileExist(p.File)
                FileRecycle(p.File)
        } catch as err {
            MsgBox("Could not delete the file.`n`n" err.Message, App.Name, "Icon! Owner" g.Hwnd)
            return
        }
        ReleaseAll()
        App.Profiles.RemoveAt(plv.GetNext())
        App.DiskSig := FolderSignature()
        ApplyChanges()
        FillProfiles()
    }

    EditDetails() {
        if !IsObject(p := Current())
            return
        if EditProfile(g, p, "Profile") {
            Changed(p)
            FillProfiles()
        }
    }

    EditScope() {
        if !IsObject(p := Current())
            return
        picked := ChoosePrograms(g, p.Match)
        if IsObject(picked) {
            p.Match := picked
            Changed(p)
        }
    }

    AddKey() {
        if !IsObject(p := Current())
            return
        b := NewBinding("", "")
        if EditBinding(g, p, b) {
            p.Keys.Push(b)
            Changed(p, p.Keys.Length)
        }
    }

    EditKey() {
        p := Current(), row := klv.GetNext()
        if (IsObject(p) && row > 0 && EditBinding(g, p, p.Keys[row]))
            Changed(p, row)
    }

    ToggleKey() {
        p := Current(), row := klv.GetNext()
        if (!IsObject(p) || row = 0)
            return
        p.Keys[row].Enabled := !p.Keys[row].Enabled
        Changed(p, row)
    }

    RemoveKey() {
        p := Current(), row := klv.GetNext()
        if (!IsObject(p) || row = 0)
            return
        ReleaseAll()
        p.Keys.RemoveAt(row)
        Changed(p, Min(row, p.Keys.Length))
    }

    CloseMain() {
        App.Win := ""
        App.RefreshWin := ""
        g.Destroy()
    }
}

;=============================================================================
;  Dialogs
;=============================================================================
NewDialog(owner, title) {
    d := Gui("-MinimizeBox -MaximizeBox +Owner" owner.Hwnd, title)
    d.MarginX := 16
    d.MarginY := 14
    d.SetFont("s10", "Segoe UI")
    return d
}

; Shows a dialog and waits for it. "ok" is asked when OK is pressed, and may
; return false to keep the dialog open.
RunDialog(d, owner, ok) {
    done := false
    d["OK"].OnEvent("Click", (*) => ok() ? Finish(true) : "")
    d["Cancel"].OnEvent("Click", (*) => Finish(false))
    d.OnEvent("Close", (*) => Finish(false))
    d.OnEvent("Escape", (*) => Finish(false))
    App.Modal += 1
    owner.Opt("+Disabled")
    d.Show()
    WinWaitClose(d.Hwnd)
    return done

    Finish(result) {
        done := result
        App.Modal -= 1
        owner.Opt("-Disabled")
        d.Destroy()
    }
}

Complain(d, text) {
    MsgBox(text, App.Name, "Icon! Owner" d.Hwnd)
    return false
}

EditProfile(owner, p, title) {
    d := NewDialog(owner, title)
    d.AddText("xm ym w90 h26 +0x200", "Name")
    d.AddEdit("x+6 yp w340 h26 vName", p.Name)
    d.AddText("xm y+10 w90 h26 +0x200", "Description")
    d.AddEdit("x+6 yp w340 h26 vDesc", p.Desc)
    d.AddText("xm y+10 w90 h26 +0x200", "Works in")
    d.AddEdit("x+6 yp w204 h26 vMatch", JoinList(p.Match))
    d.AddButton("x+6 yp-1 w130 h28", "Choose programs").OnEvent("Click", Choose)
    d.AddText("x112 y+6 w340 c606060", "Leave empty for every program.")
    d.AddButton("x252 y+16 w96 h30 Default vOK", "OK")
    d.AddButton("x+8 yp w96 h30 vCancel", "Cancel")
    return RunDialog(d, owner, Accept)

    Choose(*) {
        picked := ChoosePrograms(d, SplitList(d["Match"].Value))
        if IsObject(picked)
            d["Match"].Value := JoinList(picked)
    }

    Accept() {
        name := CleanText(d["Name"].Value)
        if (name = "")
            return Complain(d, "Give the profile a name.")
        p.Name  := name
        p.Desc  := CleanText(d["Desc"].Value)
        p.Match := SplitList(CleanText(d["Match"].Value))
        return true
    }
}

; Returns the new list, or "" when cancelled.
ChoosePrograms(owner, current) {
    listed := Map()
    filling := false

    d := NewDialog(owner, "Choose programs")
    d.AddText("xm ym w560", "Tick the programs this profile should work in. Tick nothing for every program.")
    lv := d.AddListView("xm y+8 w560 h260 Checked -Multi", ["Program", "Window"])
    lv.OnEvent("ItemCheck", (*) => Ticked())
    d.AddButton("xm y+8 w150 h30", "Click on a window").OnEvent("Click", Pick)
    d.AddButton("x+8 yp w96 h30", "Refresh").OnEvent("Click", (*) => Fill())
    d.AddText("xm y+12 w66 h26 +0x200", "Programs")
    ed := d.AddEdit("x+6 yp w488 h26", JoinList(current))
    ed.OnEvent("LoseFocus", (*) => Fill())
    d.AddText("x88 y+6 w488 c606060", "* matches anything: Hotline*.exe. Part of a window title works too.")
    d.AddButton("x376 y+14 w96 h30 Default vOK", "OK")
    d.AddButton("x+8 yp w96 h30 vCancel", "Cancel")
    Fill()

    result := ""
    return RunDialog(d, owner, Accept) ? result : ""

    Accept() {
        result := SplitList(CleanText(ed.Value))
        return true
    }

    ; One row for each program with a window open, plus the ones already chosen.
    Fill() {
        filling := true
        chosen := Map()
        for item in SplitList(ed.Value)
            chosen[StrLower(item)] := item
        listed := Map()
        lv.Opt("-Redraw")
        lv.Delete()
        for hwnd in WinGetList() {
            exe := title := ""
            try exe := WinGetProcessName(hwnd), title := WinGetTitle(hwnd)
            k := StrLower(exe)
            if (exe = "" || title = "" || title = "Program Manager" || listed.Has(k) || WinGetPID(hwnd) = ProcessExist())
                continue
            listed[k] := true
            lv.Add(chosen.Has(k) ? "Check" : "", exe, title)
        }
        for k, item in chosen {
            if !listed.Has(k) {
                listed[k] := true
                lv.Add("Check", item, "")
            }
        }
        lv.ModifyCol(1, 190)
        lv.ModifyCol(2, 344)
        lv.Opt("+Redraw")
        filling := false
    }

    Ticked() {
        if filling
            return
        picked := []
        row := 0
        while (row := lv.GetNext(row, "Checked"))
            picked.Push(lv.GetText(row, 1))
        ed.Value := JoinList(picked)
    }

    Pick(*) {
        exe := PickWindow(d)
        if (exe = "")
            return
        items := SplitList(ed.Value)
        for item in items {
            if (item = exe)
                return
        }
        items.Push(exe)
        ed.Value := JoinList(items)
        Fill()
    }
}

PickWindow(owner) {
    exe := ""
    done := false
    tip := PromptBox(owner, "Click the window you want.", "Esc cancels.")
    Pause(true)
    Hotkey("*LButton", Clicked, "On")
    Hotkey("*Escape", (*) => done := true, "On")
    while !done
        Sleep(20)
    Hotkey("*LButton", "Off")
    Hotkey("*Escape", "Off")
    Pause(false)
    tip.Destroy()
    WinActivate(owner.Hwnd)
    return exe

    Clicked(*) {
        MouseGetPos(, , &hwnd)
        try {
            if (WinGetPID(hwnd) != ProcessExist())
                exe := WinGetProcessName(hwnd)
        }
        done := true
    }
}

PromptBox(owner, big, small) {
    tip := Gui("+AlwaysOnTop -Caption +Border +Owner" owner.Hwnd)
    tip.BackColor := "White"
    tip.MarginX := 24
    tip.MarginY := 20
    tip.SetFont("s13 w600", "Segoe UI")
    tip.AddText("w300 Center", big)
    tip.SetFont("s10 w400")
    tip.AddText("w300 Center c606060", small)
    tip.Show()
    return tip
}

EditBinding(owner, p, b) {
    d := NewDialog(owner, b.From = "" ? "Add key" : "Edit key")
    d.AddText("xm ym w110 h28 +0x200", "When I press")
    d.AddEdit("x+6 yp w180 h28 vFrom", b.From)
    d.AddButton("x+6 yp-1 w110 h30", "Press it").OnEvent("Click", (*) => Capture("From", false))
    d.AddText("xm y+10 w110 h28 +0x200", "Program gets")
    d.AddComboBox("x+6 yp+1 w180 vTo", ["RButton", "LButton", "MButton", "none"]).Text := b.To
    d.AddButton("x+6 yp-2 w110 h30", "Press it").OnEvent("Click", (*) => Capture("To", true))
    d.AddText("x132 y+6 w300 c606060", "RButton is right click. none blocks the key. Combos work too: Ctrl+c")

    d.AddText("xm y+14 w110 h28 +0x200", "How")
    modes := ["hold", "tap", "toggle", "turbo"]
    dd := d.AddDropDownList("x+6 yp+1 w300 vMode", ["Hold: down for as long as I hold it", "Tap: one quick press"
        , "Toggle: press for on, press again for off", "Turbo: repeats while I hold it"])
    for i, mode in modes {
        if (mode = b.Mode)
            dd.Choose(i)
    }
    dd.OnEvent("Change", (*) => ShowTurbo())
    d.AddText("xm y+10 w110 h28 +0x200 vTurboLabel", "Repeat every")
    d.AddEdit("x+6 yp w60 h28 Number vInterval", b.Interval)
    d.AddText("x+6 yp w150 h28 +0x200 vTurboUnit", "milliseconds")
    d.AddText("xm y+10 w110 h28 +0x200", "Note")
    d.AddEdit("x+6 yp w300 h28 vNote", b.Note)
    d.AddCheckbox("x132 y+12 w300 vPass", "Also send the key I pressed").Value := b.Pass

    d.AddButton("x232 y+18 w96 h30 Default vOK", "OK")
    d.AddButton("x+8 yp w96 h30 vCancel", "Cancel")
    ShowTurbo()
    return RunDialog(d, owner, Accept)

    ShowTurbo() {
        for name in ["TurboLabel", "Interval", "TurboUnit"]
            d[name].Enabled := (modes[dd.Value] = "turbo")
    }

    Capture(name, combo) {
        key := CaptureKey(d, combo)
        if (key != "")
            d[name].Text := key
    }

    Accept() {
        c := NewBinding(TextToKey(d["From"].Value), TextToKey(d["To"].Text))
        if (c.From = "")
            return Complain(d, "Choose the key you want to press.")
        if (c.To = "")
            return Complain(d, "Choose what the program should get, or none to block the key.")
        if (problem := BindingProblem(c))
            return Complain(d, StrTitle(SubStr(problem, 1, 1)) SubStr(problem, 2) "`n`nUse 'Press it' if you are not sure of the name.")
        if HasSource(p, c.From, b)
            return Complain(d, PrettyKey(c.From) " already does something in this profile.")
        b.From     := c.From
        b.To       := c.To
        b.Mode     := modes[dd.Value]
        b.Interval := Max(20, Integer("0" d["Interval"].Value))
        b.Note     := CleanText(d["Note"].Value)
        b.Pass     := d["Pass"].Value ? true : false
        return true
    }
}

; Waits for a key or mouse button and returns its name, or "" on Esc. With
; "combo", modifiers held at the time are included: Ctrl+c.
CaptureKey(owner, combo) {
    result := ""
    mods := []
    buttons := ["LButton", "RButton", "MButton", "XButton1", "XButton2", "WheelUp", "WheelDown"]

    tip := PromptBox(owner, "Press a key or mouse button", "Esc cancels.")
    Pause(true)
    ih := InputHook("L0 T15")
    ih.KeyOpt("{All}", "NS")
    ih.OnKeyDown := KeyDown
    ih.OnKeyUp := KeyUp
    ih.Start()
    for name in buttons
        Hotkey("*" name, Clicked, "On")
    ih.Wait()
    for name in buttons {           ; swallow the release too, so nothing gets clicked
        if !IsWheel(name)
            KeyWait(name, "T1")
        Hotkey("*" name, "Off")
    }
    Pause(false)
    tip.Destroy()
    WinActivate(owner.Hwnd)
    return result

    KeyDown(ih, vk, sc) {
        key := GetKeyName(Format("vk{:x}sc{:x}", vk, sc))
        if (key = "Escape")
            ih.Stop()
        else if (combo && RegExMatch(key, "i)^[LR]?(Control|Ctrl|Shift|Alt|Win)$")) {
            for held in mods {
                if (held = key)
                    return
            }
            mods.Push(key)
        } else
            Take(key)
    }

    KeyUp(ih, vk, sc) {
        if (mods.Length > 0) {          ; a modifier pressed on its own
            result := mods.Pop()
            ih.Stop()
        }
    }

    Clicked(hk) {
        Take(SubStr(hk, 2))
    }

    Take(key) {
        for held in mods
            result .= RegExReplace(held, "i)^[LR]?(Ctrl|Shift|Alt)$|^[LR]?(Con)trol$", "$1$2") "+"
        result := StrReplace(result, "Con+", "Ctrl+") key
        ih.Stop()
    }
}

ShowOptions(owner) {
    startup := A_Startup "\Remap.lnk"
    d := NewDialog(owner, "Options")
    d.AddText("xm ym w150 h26 +0x200", "On / off hotkey")
    d.AddEdit("x+6 yp w120 h26 vToggle", App.ToggleHk)
    d.AddText("xm y+10 w150 h26 +0x200", "Open window hotkey")
    d.AddEdit("x+6 yp w120 h26 vWindow", App.WindowHk)
    d.AddText("x+10 yp w150 h26 +0x200 c606060", "Empty for none")
    d.AddCheckbox("xm y+16 w430 vStartup", "Start with Windows").Value := FileExist(startup) != ""
    d.AddCheckbox("xm y+10 w430 vToasts", "Show a message when remapping turns on or off").Value := App.Toasts
    d.AddCheckbox("xm y+10 w430 vInput", "Send with SendInput (only if a program ignores remapped keys)").Value := App.SendWith = "Input"
    d.AddButton("x246 y+18 w96 h30 Default vOK", "OK")
    d.AddButton("x+8 yp w96 h30 vCancel", "Cancel")
    if !RunDialog(d, owner, Accept)
        return
    owner["Master"].Text := "Remapping on" (App.ToggleHk = "" ? "" : " (" App.ToggleHk ")")

    Accept() {
        toggle := Trim(d["Toggle"].Value), window := Trim(d["Window"].Value)
        for hk in [toggle, window] {
            if (hk != "" && !KeyExists(RegExReplace(hk, "^[~*$#!^+<>]+(?=.)")))
                return Complain(d, "'" hk "' is not a hotkey. Try something like F8 or ^!r (Ctrl+Alt+R).")
        }
        if (toggle != "" && toggle = window)
            return Complain(d, "The two hotkeys have to be different.")
        try {
            if (d["Startup"].Value && !FileExist(startup))
                FileCreateShortcut(A_AhkPath, startup, A_ScriptDir, '"' A_ScriptFullPath '"')
            else if (!d["Startup"].Value && FileExist(startup))
                FileDelete(startup)
        } catch as err {
            return Complain(d, "Could not change the startup shortcut.`n`n" err.Message)
        }
        App.ToggleHk := toggle
        App.WindowHk := window
        App.Toasts   := d["Toasts"].Value ? true : false
        App.SendWith := d["Input"].Value ? "Input" : "Event"
        ReleaseAll()
        RegisterGlobal()
        SaveSettings()
        return true
    }
}

ShowHelp(owner) {
    text := "
    (
    A profile is a set of remapped keys and the programs they work in. Tick a profile to turn it on. It does nothing outside its programs.

    Your original key is blocked, so pressing E for a right click does not also type an E. Edit the key and tick 'Also send the key I pressed' if you want both.

    If two profiles use the same key, the one made for the program you are in wins over one that works everywhere.

    If nothing happens in your game, press Choose programs, then Click on a window, and click the game. If the game runs as administrator, Remap has to as well.

    Changes save themselves. You can also edit the files in the profiles folder by hand and Remap picks them up.
    )"
    MsgBox(text, App.Name " " App.Ver, "Owner" owner.Hwnd)
}

;=============================================================================
;  Starter profiles, written when there is no profiles folder yet. These are
;  the files from the repository; tests\unit.ahk checks that they match.
;=============================================================================
StarterProfiles() {
    files := Map()
    files["arrow-keys-as-wasd.ini"] := "
(
; Choose your game before turning this on, or the arrows type letters everywhere.

[profile]
name        = Arrow keys as WASD
description = Walk with the arrow keys in games that only read WASD.
enabled     = no
match       =

[keys]
Up    = w
Left  = a
Down  = s
Right = d

)"
    files["caps-lock-to-ctrl.ini"] := "
(
[profile]
name        = Caps Lock to Ctrl
description = Caps Lock acts as Ctrl.
enabled     = no
match       =

[keys]
CapsLock = Ctrl

)"
    files["hotline-miami.ini"] := "
(
; Press E to throw or pick up, instead of right clicking the trackpad.
; "Hotline*.exe" covers both games, whatever the exe is called in your copy.

[profile]
name        = Hotline Miami
description = Throw and pick up with E instead of right click.
enabled     = yes
match       = Hotline*.exe

[keys]
e     = RButton          ; throw / pick up
q     = LButton, off     ; attack with Q as well

; Movement. Off by default: turn these on to walk with the arrow keys.
Up    = w, off
Left  = a, off
Down  = s, off
Right = d, off

)"
    files["laptop-trackpad.ini"] := "
(
; Mouse buttons on the keyboard, for trackpads that make them awkward.

[profile]
name        = Laptop trackpad
description = Right click and middle click from the keyboard.
enabled     = no
match       =

[keys]
RAlt  = RButton          ; right click
RCtrl = MButton, off     ; middle click, opens links in a new tab

)"
    files["no-windows-key.ini"] := "
(
[profile]
name        = No Windows key
description = Stops the Windows key from minimising your game.
enabled     = no
match       =

[keys]
LWin = none              ; none = swallow the key, send nothing
RWin = none

)"
    for name, text in files
        files[name] := StrReplace(text, "`n", "`r`n")
    return files
}
