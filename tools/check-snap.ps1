# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# Asks the real window whether its maximise button offers Windows snap layouts.
Add-Type @'
using System;using System.Runtime.InteropServices;
public class S{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindowEx(IntPtr p,IntPtr a,string c,string t);[DllImport("user32.dll")]public static extern IntPtr SendMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern bool IsZoomed(IntPtr h);[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);public struct R{public int a,b,c,d;}
public static IntPtr Main(uint pid){IntPtr h=IntPtr.Zero;while((h=FindWindowEx(IntPtr.Zero,h,"Tauri Window",null))!=IntPtr.Zero){uint p;GetWindowThreadProcessId(h,out p);if(p==pid)return h;}return h;}}
'@
$root = Split-Path $PSScriptRoot; $env:TYPECHEST_DATA_DIR="$root/.fixtures/measure"; $env:WEBVIEW2_USER_DATA_FOLDER="$root/.fixtures/webview-measure"
$p=Start-Process "$root/src-tauri/target/release/typechest.exe" -PassThru; Start-Sleep 4
foreach($i in 1..30){ $m=[S]::Main($p.Id); $o=[S]::FindWindowEx($m,[IntPtr]::Zero,'TypechestMaximizeArea',[NullString]::Value); if($o -ne [IntPtr]::Zero){break}; Start-Sleep -Milliseconds 500 }
"main $m overlay $o"
if($o -ne [IntPtr]::Zero){ $r=New-Object S+R; [void][S]::GetWindowRect($o,[ref]$r); "size $($r.c-$r.a)x$($r.d-$r.b)"; "hit test $([S]::SendMessage($o,0x84,0,0)) (9 = maximise button)"; "zoomed before $([S]::IsZoomed($m))"; [void][S]::SendMessage($o,0xA2,[IntPtr]9,0); Start-Sleep 1; "zoomed after click $([S]::IsZoomed($m))"; [void][S]::SendMessage($o,0xA2,[IntPtr]9,0); Start-Sleep 1; "zoomed after second $([S]::IsZoomed($m))"}
[void]$p.CloseMainWindow(); if(-not $p.WaitForExit(8000)){Stop-Process -Id $p.Id}
