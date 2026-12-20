#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{18F3B901-580F-49B5-8FCD-F7A776DFA8AE}
AppName=Stillpad
AppVersion={#AppVersion}
AppVerName=Stillpad {#AppVersion}
AppPublisher=Hoyle95
AppPublisherURL=https://github.com/Hoyle95/stillpad
AppSupportURL=https://github.com/Hoyle95/stillpad/issues
AppUpdatesURL=https://github.com/Hoyle95/stillpad/releases
VersionInfoVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\Stillpad
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\dist
OutputBaseFilename=Stillpad-installer-{#AppVersion}
SetupIconFile=..\assets\stillpad.ico
UninstallDisplayIcon={app}\stillpad.exe
UninstallDisplayName=Stillpad
WizardStyle=modern dynamic
WizardSmallImageFile=..\assets\installer-small.png
WizardSmallImageFileDynamicDark=..\assets\installer-small.png
WizardImageFile=..\assets\installer-large.png
WizardImageFileDynamicDark=..\assets\installer-large-dark.png
Compression=lzma2/max
SolidCompression=yes
ChangesAssociations=yes
ChangesEnvironment=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WizardSelectTasks=Welcome to Stillpad
SelectTasksDesc=Simple and calm. A few choices, then you're done.
SelectTasksLabel2=Tick anything you'd like, then click Install.
FinishedHeadingLabel=Stillpad is ready
FinishedLabel=Stillpad is installed. You can open it from the Start menu.

[Tasks]
Name: "desktopicon"; Description: "Add a desktop shortcut"; Flags: unchecked
Name: "addtopath"; Description: "Add Stillpad to your PATH, so you can type stillpad in a terminal"
Name: "replacenotepad"; Description: "Replace Notepad everywhere: anything that opens Notepad opens Stillpad instead. Asks for admin once. Other Windows accounts on this PC would lose Notepad."; Flags: unchecked

[Files]
Source: "..\target\release\stillpad.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Stillpad"; Filename: "{app}\stillpad.exe"
Name: "{userdesktop}\Stillpad"; Filename: "{app}\stillpad.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\Stillpad.Text"; ValueType: string; ValueData: "Text Document"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Stillpad.Text\DefaultIcon"; ValueType: string; ValueData: "{app}\stillpad.exe,0"
Root: HKCU; Subkey: "Software\Classes\Stillpad.Text\shell\open\command"; ValueType: string; ValueData: """{app}\stillpad.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Stillpad"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\shell\open\command"; ValueType: string; ValueData: """{app}\stillpad.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Stillpad"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\stillpad.exe"; ValueType: string; ValueData: "{app}\stillpad.exe"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\stillpad.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"
Root: HKCU; Subkey: "Software\Stillpad\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Stillpad"
Root: HKCU; Subkey: "Software\Stillpad\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A plain text editor with tabs. Simple and calm."
Root: HKCU; Subkey: "Software\Stillpad\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\stillpad.exe,0"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Stillpad"; ValueData: "Software\Stillpad\Capabilities"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\.txt\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".txt"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".txt"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.text\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".text"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".text"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.log\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".log"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".log"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.ini\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".ini"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ini"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.cfg\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".cfg"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".cfg"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.conf\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".conf"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".conf"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.md\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".md"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".md"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.csv\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".csv"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".csv"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.json\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".json"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".json"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.xml\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".xml"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xml"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.yaml\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".yaml"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".yaml"; ValueData: "Stillpad.Text"
Root: HKCU; Subkey: "Software\Classes\.yml\OpenWithProgids"; ValueType: string; ValueName: "Stillpad.Text"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\Applications\stillpad.exe\SupportedTypes"; ValueType: string; ValueName: ".yml"; ValueData: ""
Root: HKCU; Subkey: "Software\Stillpad\Capabilities\FileAssociations"; ValueType: string; ValueName: ".yml"; ValueData: "Stillpad.Text"

[Run]
Filename: "{app}\stillpad.exe"; Description: "Open Stillpad"; Flags: nowait postinstall skipifsilent
Filename: "{app}\stillpad.exe"; Flags: nowait skipifnotsilent; Check: ReopenAfterUpdate

[Code]
const
  IFEOKey = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\notepad.exe';

var
  DefaultButton: TNewButton;
  UpdatingFromApp: Boolean;

function DebuggerValue: String;
begin
  Result := '"' + ExpandConstant('{app}\stillpad.exe') + '" --replacing-notepad';
end;

function NotepadKeys: TArrayOfString;
var
  Names: TArrayOfString;
  I, N: Integer;
  FullPath: String;
begin
  SetArrayLength(Result, 1);
  Result[0] := IFEOKey;
  N := 1;
  if RegGetSubkeyNames(HKLM64, IFEOKey, Names) then
    for I := 0 to GetArrayLength(Names) - 1 do
      if RegQueryStringValue(HKLM64, IFEOKey + '\' + Names[I], 'FilterFullPath', FullPath) then
      begin
        SetArrayLength(Result, N + 1);
        Result[N] := IFEOKey + '\' + Names[I];
        N := N + 1;
      end;
end;

function IsOurs(Key: String): Boolean;
var
  Existing: String;
begin
  Result := RegQueryStringValue(HKLM64, Key, 'Debugger', Existing) and (Pos('stillpad.exe', Lowercase(Existing)) > 0);
end;

function NotepadIsOurs: Boolean;
var
  Keys: TArrayOfString;
  I: Integer;
begin
  Result := False;
  Keys := NotepadKeys;
  for I := 0 to GetArrayLength(Keys) - 1 do
    if IsOurs(Keys[I]) then
    begin
      Result := True;
      exit;
    end;
end;

function NotepadFullyOurs: Boolean;
var
  Keys: TArrayOfString;
  I: Integer;
  Existing: String;
begin
  Result := True;
  Keys := NotepadKeys;
  for I := 0 to GetArrayLength(Keys) - 1 do
    if not (RegQueryStringValue(HKLM64, Keys[I], 'Debugger', Existing) and (Existing = DebuggerValue)) then
    begin
      Result := False;
      exit;
    end;
end;

procedure GetSystemTimeAsFileTime(var Time: TFileTime);
external 'GetSystemTimeAsFileTime@kernel32.dll stdcall';

function FileTimeValue(Time: TFileTime): Int64;
begin
  Result := Int64(Time.dwHighDateTime) * 4294967296 + Int64(Time.dwLowDateTime);
end;

function SessionJustSaved: Boolean;
var
  Found: TFindRec;
  Current: TFileTime;
  Age: Int64;
begin
  Result := False;
  if not FindFirst(ExpandConstant('{localappdata}\Stillpad\session'), Found) then
    exit;
  FindClose(Found);
  GetSystemTimeAsFileTime(Current);
  Age := FileTimeValue(Current) - FileTimeValue(Found.LastWriteTime);
  Result := (Age >= 0) and (Age <= 1200000000);
end;

function InitializeSetup: Boolean;
begin
  UpdatingFromApp := (ExpandConstant('{param:update|0}') = '1') or SessionJustSaved;
  Result := True;
end;

function ReopenAfterUpdate: Boolean;
begin
  Result := UpdatingFromApp or SessionJustSaved;
end;

function ForCmd(S: String): String;
var
  I: Integer;
begin
  Result := '';
  for I := 1 to Length(S) do
  begin
    if Pos(S[I], '^&|<>()%') > 0 then
      Result := Result + '^';
    Result := Result + S[I];
  end;
end;

procedure RunElevated(Commands: String);
var
  Code: Integer;
begin
  if Commands <> '' then
    ShellExec('runas', ExpandConstant('{cmd}'), '/d /v:off /c ' + Commands, '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

procedure ReplaceNotepad;
var
  Keys: TArrayOfString;
  I: Integer;
  Commands: String;
begin
  Keys := NotepadKeys;
  Commands := '';
  for I := 0 to GetArrayLength(Keys) - 1 do
  begin
    if Commands <> '' then
      Commands := Commands + ' & ';
    Commands := Commands + 'reg add "HKLM\' + Keys[I] + '" /v Debugger /t REG_SZ /d "\"' + ForCmd(ExpandConstant('{app}\stillpad.exe')) + '\" --replacing-notepad" /f /reg:64';
  end;
  RunElevated(Commands);
end;

procedure GiveNotepadBack;
var
  Keys: TArrayOfString;
  I: Integer;
  Commands: String;
begin
  Keys := NotepadKeys;
  Commands := '';
  for I := 0 to GetArrayLength(Keys) - 1 do
    if IsOurs(Keys[I]) then
    begin
      if Commands <> '' then
        Commands := Commands + ' & ';
      Commands := Commands + 'reg delete "HKLM\' + Keys[I] + '" /v Debugger /f /reg:64';
    end;
  RunElevated(Commands);
end;

procedure OpenDefaultApps(Sender: TObject);
var
  Code: Integer;
begin
  ShellExec('open', 'ms-settings:defaultapps?registeredAppUser=Stillpad', '', '', SW_SHOW, ewNoWait, Code);
end;

procedure InitializeWizard;
begin
  DefaultButton := TNewButton.Create(WizardForm);
  DefaultButton.Parent := WizardForm;
  DefaultButton.Caption := 'Make Stillpad your default';
  DefaultButton.Left := WizardForm.ClientWidth - WizardForm.CancelButton.Left - WizardForm.CancelButton.Width;
  DefaultButton.Top := WizardForm.NextButton.Top;
  DefaultButton.Height := WizardForm.NextButton.Height;
  DefaultButton.Width := ScaleX(190);
  DefaultButton.OnClick := @OpenDefaultApps;
  DefaultButton.Visible := False;
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  DefaultButton.Visible := CurPageID = wpFinished;
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

function SameFolder(A, B: String): Boolean;
begin
  Result := Lowercase(RemoveBackslashUnlessRoot(Trim(A))) = Lowercase(RemoveBackslashUnlessRoot(Trim(B)));
end;

function UserPath: String;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Result) then
    Result := '';
end;

function OnPath: Boolean;
var
  Rest, Part: String;
  Cut: Integer;
begin
  Result := False;
  Rest := UserPath;
  while Rest <> '' do
  begin
    Cut := Pos(';', Rest);
    if Cut = 0 then
    begin
      Part := Rest;
      Rest := '';
    end
    else
    begin
      Part := Copy(Rest, 1, Cut - 1);
      Rest := Copy(Rest, Cut + 1, Length(Rest));
    end;
    if SameFolder(Part, ExpandConstant('{app}')) then
    begin
      Result := True;
      exit;
    end;
  end;
end;

procedure AddToPath;
var
  Current: String;
begin
  if OnPath then
    exit;
  Current := UserPath;
  if (Current <> '') and (Current[Length(Current)] <> ';') then
    Current := Current + ';';
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Current + ExpandConstant('{app}'));
end;

procedure RemoveFromPath;
var
  Rest, Part, Kept: String;
  Cut: Integer;
begin
  if not OnPath then
    exit;
  Rest := UserPath;
  Kept := '';
  while Rest <> '' do
  begin
    Cut := Pos(';', Rest);
    if Cut = 0 then
    begin
      Part := Rest;
      Rest := '';
    end
    else
    begin
      Part := Copy(Rest, 1, Cut - 1);
      Rest := Copy(Rest, Cut + 1, Length(Rest));
    end;
    if (Part <> '') and not SameFolder(Part, ExpandConstant('{app}')) then
    begin
      if Kept <> '' then
        Kept := Kept + ';';
      Kept := Kept + Part;
    end;
  end;
  RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Kept);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep <> ssPostInstall then
    exit;
  if WizardIsTaskSelected('addtopath') then
    AddToPath
  else
    RemoveFromPath;
  if WizardSilent then
    exit;
  if WizardIsTaskSelected('replacenotepad') then
  begin
    if not NotepadFullyOurs then
    begin
      ReplaceNotepad;
      if not NotepadFullyOurs then
        MsgBox('Notepad was not replaced. Windows did not give permission, or the change failed. Stillpad itself is installed and works. To try again, run this installer again.', mbInformation, MB_OK);
    end;
  end
  else if NotepadIsOurs then
  begin
    GiveNotepadBack;
    if NotepadIsOurs then
      MsgBox('Notepad still opens Stillpad. Windows did not give permission to change it back, or the change failed. To try again, run this installer again.', mbInformation, MB_OK);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usUninstall then
    exit;
  if NotepadIsOurs then
  begin
    GiveNotepadBack;
    if NotepadIsOurs then
    begin
      SuppressibleMsgBox('Stillpad was not removed. Notepad on this PC still opens Stillpad, and Windows did not give permission to change that back. Removing Stillpad now would leave Notepad unable to open. Run the uninstaller again and choose Yes when Windows asks.', mbError, MB_OK, IDOK);
      Abort;
    end;
  end;
  RemoveFromPath;
end;
