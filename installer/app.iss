; Everything the installer knows about the app. Inno Setup reads this file, and so does build.rs for the window, which
; is why each line is a plain `#define Name "text"`.

#define AppName "Lumen"
; build.ps1 -Version and -Icon come before these two.
#ifndef AppVersion
  #define AppVersion "1.4.0"
#endif
#ifndef AppIcon
  #define AppIcon "sample\lumen.ico"
#endif
; The line under the name, and the publisher in the settings of Windows.
#define AppPublisher "Northwind"
; Never change it: a new one would install beside the old version.
#define AppId "Northwind.Lumen"
#define AppExe "lumen.exe"

; Where the program goes, and the folder it writes to itself ("": it writes nothing). Both begin with {localappdata} or
; {userappdata}, or are a full path.
#define AppDir "{localappdata}\Programs\Lumen"
#define DataDir "{localappdata}\Lumen"

; `lumen.exe --quit` ends the running app, which may first finish its work ("": people have to close it themselves).
#define QuitArgument "--quit"

; Up to two switches: the task in setup.iss, on or off at the first installation, its words. "" for none.
#define Switch1 "desktopicon | off | Desktop shortcut"
#define Switch2 ""

; While the running app finishes its work.
#define WaitText "It finishes what it is saving first. This can take up to 40 seconds."
; After the installation.
#define DoneText "You'll find it in the Start menu."
; The two choices when it is removed.
#define KeepText "Your scenes and settings stay, for when you install it again."
#define DeleteText "Your scenes and settings are deleted. This can't be undone."