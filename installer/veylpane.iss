; VeylPane's installer (Inno Setup 6.7.4 or later; 6.6 brought dark mode).
;
;   iscc /DAppVersion=0.4.0 /DArch=x64 /DSourceExe=..\dist\VeylPane-0.4.0-x64.exe /O..\dist installer\veylpane.iss
;
; `cargo xtask build` runs this when Inno Setup is installed. It installs for the current user by
; default (%LOCALAPPDATA%\Programs\VeylPane, no administrator approval); the first dialog also offers
; "all users" (Program Files). Besides the files it only writes the uninstall entry Windows lists
; under Settings > Apps, and for all users VeylPane's COM class (see [Registry]).
;
; VeylPane's own updater runs a newer setup with /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
; /NOREDIRECTIONGUARD, and /LAUNCH to start VeylPane again when it is done (with /BACKGROUND: in
; the background, no window). Without /LAUNCH (VeylPane was quit) nothing starts; the next start is
; the new version.
;
; RedirectionGuard (#406): Inno Setup 6.7.0 and later turn on this Windows mitigation for Setup,
; and a process with it can't follow junctions a standard user made (Scoop's `current`: os error
; 448). 6.7.0 to 6.7.3 pass it on to the VeylPane started by [Run], and so does 6.7.4 when Setup
; didn't have to ask for elevation, as in a per-user install; VeylPane then starts itself again
; through the desktop shell (crates/app/src/platform/windows/redirection_guard.rs). An update is
; per-user and silent, so the updater turns the mitigation off for it (/NOREDIRECTIONGUARD); an
; install started by hand keeps it.
; Uninstalling runs `veylpane.exe --uninstall --quiet` first, which undoes what VeylPane changed
; itself (the search service, "Open folders in VeylPane", saved passwords, its data folders).
; Settings are kept or removed as asked; /KEEPSETTINGS or /REMOVESETTINGS answer for the in-app
; "Remove VeylPane from this PC".
;
; The program file goes in as veylpane.exe.new, is started once to see that it runs, and takes the
; name veylpane.exe by two renames, the old one becoming veylpane.exe.kept (`PutNewIn`).

; 6.7.0 to 6.7.3 pass RedirectionGuard on to the programs [Run] starts (see above).
#if Ver < EncodeVer(6,7,4)
  #error Inno Setup 6.7.4 or later is needed (6.7.0 to 6.7.3 pass RedirectionGuard on to VeylPane)
#endif

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
; Previews only: /DWizardMode=light or dark; releases follow Windows (dynamic).
#ifndef WizardMode
  #define WizardMode "dynamic"
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to veylpane.exe>
#endif
#if Arch == "arm64"
  #define ArchSuffix "-arm64"
  #define ArchAllowed "arm64"
  #define ArchInstall64 "arm64"
#elif Arch == "x86"
  #define ArchSuffix "-x86"
  #define ArchAllowed "x86compatible"
  #define ArchInstall64 ""
#else
  #define ArchSuffix "-x64"
  #define ArchAllowed "x64compatible"
  #define ArchInstall64 "x64compatible"
#endif

[Setup]
AppId={{7B4C2E91-8A3D-4F5B-9E12-6C0D8A3E51B7}
AppName=VeylPane
AppVersion={#AppVersion}
AppVerName=VeylPane {#AppVersion}
AppPublisher=VeylPane contributors
AppPublisherURL=https://github.com/OWNER/VeylPane
AppSupportURL=https://github.com/OWNER/VeylPane/issues
AppUpdatesURL=https://github.com/OWNER/VeylPane/releases
VersionInfoVersion={#Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)}
VersionInfoProductName=VeylPane
VersionInfoDescription=VeylPane setup
DefaultDirName={autopf}\VeylPane
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#ArchAllowed}
#if ArchInstall64 != ""
ArchitecturesInstallIn64BitMode={#ArchInstall64}
#endif
MinVersion=10.0.17763
OutputBaseFilename=VeylPane-{#AppVersion}{#ArchSuffix}-setup
SetupIconFile=..\crates\app\assets\brand\veylpane.ico
UninstallDisplayIcon={app}\veylpane.exe
UninstallDisplayName=VeylPane
WizardStyle=modern {#WizardMode}
WizardSizePercent=100
WizardImageFile=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFile=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
; Dynamic mode takes separate images for dark; the transparent ones work on both backgrounds.
WizardImageFileDynamicDark=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
WizardImageAlphaFormat=defined
WizardImageStretch=no
WizardImageBackColor=$fbfbfb
WizardImageBackColorDynamicDark=$272727
Compression=lzma2/max
SolidCompression=yes
; VeylPane is asked to quit first (PrepareToInstall). Nothing else is closed: see above.
CloseApplications=no
RestartApplications=no
; A log in the temp folder every time: an update runs unseen, and its log says why it failed.
SetupLogging=yes

; Traditional and Simplified Chinese when this Inno Setup has them (they ship as unofficial
; translations in some versions).
#define ZhTw FileExists(CompilerPath + "Languages\ChineseTraditional.isl")
#define ZhCn FileExists(CompilerPath + "Languages\ChineseSimplified.isl")

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
#if ZhTw
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
#endif
#if ZhCn
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif

[Messages]
; The tasks page starts the install (no Ready page), and its button says so.
en.SelectTasksLabel2=Select the additional tasks you would like Setup to perform while installing [name], then click Install.
#if Arch == "arm64"
en.WindowsVersionNotSupported=This is the ARM64 version of VeylPane, for Windows PCs with an ARM processor. This PC needs the 64-bit or 32-bit installer from the same download page.
#if ZhTw
zhtw.WindowsVersionNotSupported=這是 VeylPane 的 ARM64 版，給使用 ARM 處理器的 Windows 電腦。這台電腦請使用同一下載頁的 x64 或 x86 安裝檔。
#endif
#if ZhCn
zhcn.WindowsVersionNotSupported=这是 VeylPane 的 ARM64 版，给使用 ARM 处理的 Windows 电脑。这台电脑请使用同一下载页的 x64 或 x86 安装包。
#endif
#endif

[CustomMessages]
en.KeepSettings=Keep your VeylPane settings, pinned folders and workspaces for next time?
#if ZhTw
zhtw.KeepSettings=要保留 VeylPane 的設定、釘選的資料夾和工作區，下次安裝時繼續使用嗎？
#endif
#if ZhCn
zhcn.KeepSettings=要保留 VeylPane 的设置、固定的文件夹和工作区，下次安装时继续使用吗？
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "veylpane.exe.new"; Flags: ignoreversion; AfterInstall: PutNewIn

[UninstallDelete]
; Setup only knows veylpane.exe.new.
Type: files; Name: "{app}\veylpane.exe"
Type: files; Name: "{app}\veylpane.exe.kept*"

[Icons]
; The installed copy's AppUserModelID (`crates/platform/src/windows/app_id.rs`): pinned from
; these, VeylPane shares the taskbar button of its windows.
Name: "{autoprograms}\VeylPane"; Filename: "{app}\veylpane.exe"; AppUserModelID: "VeylPane.VeylPane"
Name: "{autodesktop}\VeylPane"; Filename: "{app}\veylpane.exe"; AppUserModelID: "VeylPane.VeylPane"; Tasks: desktopicon

[Registry]
; All users only: "Open folders in VeylPane" points folders at VeylPane's COM class from HKCU, but
; a program running as administrator doesn't read per-user COM classes, so HKLM lets it reach
; VeylPane; RunAs "Interactive User" makes COM start veylpane.exe as the signed-in user.
Root: HKLM; Subkey: "Software\Classes\CLSID\{{9D4E7B32-6F1C-4A8D-B3E2-7C91F0A42168}"; ValueType: string; ValueName: ""; ValueData: "VeylPane"; Flags: uninsdeletekey; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{9D4E7B32-6F1C-4A8D-B3E2-7C91F0A42168}"; ValueType: string; ValueName: "AppID"; ValueData: "{{9D4E7B32-6F1C-4A8D-B3E2-7C91F0A42168}"; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{9D4E7B32-6F1C-4A8D-B3E2-7C91F0A42168}\LocalServer32"; ValueType: string; ValueName: ""; ValueData: """{app}\veylpane.exe"""; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\AppID\{{9D4E7B32-6F1C-4A8D-B3E2-7C91F0A42168}"; ValueType: string; ValueName: "RunAs"; ValueData: "Interactive User"; Flags: uninsdeletekey; Check: IsAdminInstallMode

[Run]
; Each VeylPane started here passes `--from-setup` so it starts itself again through the desktop
; shell and doesn't stay tied to Setup.
Filename: "{app}\veylpane.exe"; Parameters: "--from-setup"; Description: "{cm:LaunchProgram,VeylPane}"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\veylpane.exe"; Parameters: "--after-update 0"; Check: LaunchAfterUpdate; Flags: nowait runasoriginaluser
Filename: "{app}\veylpane.exe"; Parameters: "--from-setup --background"; Check: LaunchInBackground; Flags: nowait runasoriginaluser

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B4C2E91-8A3D-4F5B-9E12-6C0D8A3E51B7}_is1';
  { Setup's exit code when the old version is back although the files went in. }
  ExitPutBack = 100;

var
  KeepSettings: Boolean;
  { The program file, the name the old one gets, and the version Windows lists for it. }
  Exe, Kept, KeptVersion: String;
  { The new program file is in place and starts. }
  Installed: Boolean;
  { [Run] starts whatever veylpane.exe is there, the old one too. }
  StartedByRun: Boolean;

function HasParam(Name: String): Boolean;
begin
  Result := Pos(Uppercase(Name), Uppercase(GetCmdTail)) > 0;
end;

{ VeylPane's updater passes /LAUNCH so the new version starts when the silent update is done. }
function LaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and not HasParam('/BACKGROUND');
end;

{ /LAUNCH /BACKGROUND: VeylPane ran in the background with no window, and goes back to that. }
function LaunchInBackground: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and HasParam('/BACKGROUND');
end;

{ Without the Ready page, the page before it starts the install: say so on its button. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ Renames a file, trying for up to 10 s: security software may have it open for a moment. }
function RenamePatiently(From, Target: String): Boolean;
var
  I: Integer;
begin
  for I := 1 to 20 do
  begin
    Result := RenameFile(From, Target);
    if Result then
      Break;
    Sleep(500);
  end;
  Log(Format('%s to %s: %d', [ExtractFileName(From), ExtractFileName(Target), Ord(Result)]));
end;

{ Frees the name veylpane.exe.kept. }
procedure FreeKept;
var
  I: Integer;
begin
  for I := 1 to 99 do
    DeleteFile(Kept + IntToStr(I));
  if not FileExists(Kept) or DeleteFile(Kept) then
    Exit;
  for I := 1 to 99 do
    if not FileExists(Kept + IntToStr(I)) and RenameFile(Kept, Kept + IntToStr(I)) then
      Break;
end;

{ Puts the old program file back when there is none. Returns whether there is one now. }
function PutOldBack: Boolean;
begin
  Result := FileExists(Exe) or (FileExists(Kept) and RenamePatiently(Kept, Exe));
end;

{ Deletes `Key`\command when it starts this program file, and the keys above it once they are
  empty, up to but not including `Top`. }
procedure HandBack(Key, Top: String);
var
  Command: String;
begin
  if not RegQueryStringValue(HKCU, Key + '\command', '', Command) then
    Exit;
  if Pos(Lowercase('"' + Exe + '"'), Lowercase(Command)) <> 1 then
    Exit;
  RegDeleteKeyIncludingSubkeys(HKCU, Key + '\command');
  while (CompareText(Key, Top) <> 0) and RegDeleteKeyIfEmpty(HKCU, Key) do
    Key := ExtractFileDir(Key);
  Log('Handed back to File Explorer: ' + Key);
end;

{ No VeylPane is left to open folders with: File Explorer opens them again, and Win+E. }
procedure HandFoldersBack;
begin
  HandBack('Software\Classes\Folder\shell\open', 'Software\Classes\Folder');
  HandBack('Software\Classes\Folder\shell\explore', 'Software\Classes\Folder');
  HandBack('Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow',
    'Software\Classes\CLSID');
end;

{ Ask a running VeylPane to quit. Nothing happens when none is running. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  Exe := ExpandConstant('{app}\veylpane.exe');
  Kept := Exe + '.kept';
  if not RegQueryStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion) then
    KeptVersion := '';
  if FileExists(Exe) then
  begin
    { Returns once VeylPane is gone (up to 10 s). }
    Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end;
end;

{ The new program file is there as veylpane.exe.new (before [Run]): it takes the place of the old
  one if it starts, which security software may prevent. }
procedure PutNewIn;
var
  New: String;
  Code: Integer;
begin
  StartedByRun := True;
  New := Exe + '.new';
  if Exec(New, '--version', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0)
    or not FileExists(Exe) and not FileExists(Kept) then
  begin
    if not FileExists(Exe) then
      Installed := RenamePatiently(New, Exe)
    else
    begin
      FreeKept;
      Installed := RenamePatiently(Exe, Kept) and RenamePatiently(New, Exe);
    end;
  end
  else
    Log(Format('The new version does not start: %d', [Code]));
  if Installed then
    Exit;
  PutOldBack;
  DeleteFile(New);
  if not WizardSilent then
    MsgBox(SetupMessage(msgSetupAborted), mbError, MB_OK);
end;

{ What is done after a failure, with the old version back or not. }
procedure AfterFailure(Back: Boolean);
var
  Code: Integer;
  Source, Arguments: String;
begin
  Source := ExpandConstant('{srcexe}');
  if Pos('\veylpane\updates\', Lowercase(Source)) > 0 then
  begin
    DeleteFile(Source + '.failed');
    RenameFile(Source + '.minisig', Source + '.failed');
  end;
  if Back and (KeptVersion <> '') then
    RegWriteStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion);
  if not Back then
    HandFoldersBack
  else if not StartedByRun and WizardSilent and HasParam('/LAUNCH') then
  begin
    Arguments := '--after-update 0';
    if HasParam('/BACKGROUND') then
      Arguments := '--from-setup --background';
    ExecAsOriginalUser(Exe, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code);
  end;
  Log(Format('VeylPane was not installed. The version from before is there: %d', [Ord(Back)]));
  if DirExists(ExpandConstant('{localappdata}\VeylPane')) then
    FileCopy(ExpandConstant('{log}'), ExpandConstant('{localappdata}\VeylPane\setup-failed.log'), False);
end;

{ The last thing Setup does, after a failure and a cancel too. }
procedure DeinitializeSetup;
var
  Back: Boolean;
begin
  if Exe = '' then
    Exit;
  if not FileExists(Exe) then
  begin
    Installed := False;
    StartedByRun := False;
  end;
  Back := PutOldBack;
  if Installed and Back then
    DeleteFile(Kept);
  if not Installed or not Back then
    AfterFailure(Back);
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := 0;
  if not Installed or not FileExists(Exe) then
    Result := ExitPutBack;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Params: String;
  Code, I: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if HasParam('/KEEPSETTINGS') then
      KeepSettings := True
    else if HasParam('/REMOVESETTINGS') then
      KeepSettings := False
    else if UninstallSilent then
      KeepSettings := True
    else
      KeepSettings := MsgBox(CustomMessage('KeepSettings'), mbConfirmation, MB_YESNO) = IDYES;
    Params := '--uninstall --quiet';
    if KeepSettings then
      Params := Params + ' --keep-settings';
    Exec(ExpandConstant('{app}\veylpane.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code);
    for I := 1 to 30 do
    begin
      if not FileExists(ExpandConstant('{app}\veylpane.exe')) then
        Break;
      if DeleteFile(ExpandConstant('{app}\veylpane.exe')) then
        Break;
      Sleep(500);
    end;
  end;
  if CurUninstallStep = usPostUninstall then
  begin
    Exe := ExpandConstant('{app}\veylpane.exe');
    if not FileExists(Exe) then
      HandFoldersBack;
  end;
end;
