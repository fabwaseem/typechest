// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Per-user font activation on Windows 10 1809 and later. No administrator rights are used and
//! nothing under `C:\Windows` or `HKEY_LOCAL_MACHINE` is ever written.
use super::FontSystem;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HANDLE, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{AddFontResourceExW, FONT_RESOURCE_CHARACTERISTICS, RemoveFontResourceExW};
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_STATISTICS, TokenStatistics};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::WindowsAndMessaging::{HWND_BROADCAST, PostMessageW, WM_FONTCHANGE};
use windows::core::PCWSTR;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

const KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

pub struct System;

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

fn root() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
}

fn same(a: &str, b: &Path) -> bool {
    a.to_lowercase() == b.to_string_lossy().to_lowercase()
}

impl FontSystem for System {
    fn load(&self, file: &Path) -> Result<(), String> {
        let path = wide(file);
        // SAFETY: `path` ends with a zero and lives through the call.
        let added = unsafe { AddFontResourceExW(PCWSTR(path.as_ptr()), FONT_RESOURCE_CHARACTERISTICS(0), None) };
        if added == 0 {
            return Err("Windows did not accept this font.".into());
        }
        Ok(())
    }

    fn unload(&self, file: &Path) -> bool {
        let path = wide(file);
        // Windows counts loads, and a sign-in can add one of its own. The path is always a
        // copy that Typechest made, so removing every count affects nothing else.
        for _ in 0..32 {
            // SAFETY: as in `load`.
            if !unsafe { RemoveFontResourceExW(PCWSTR(path.as_ptr()), 0, None) }.as_bool() {
                return true;
            }
        }
        false
    }

    fn remember(&self, name: &str, file: &Path) -> Result<(), String> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(KEY)
            .map_err(|e| format!("Windows refused to save the font for the next sign-in ({e})."))?;
        if key.get_value::<String, _>(name).is_ok_and(|v| !same(&v, file)) {
            return Err("Windows already has an entry with this name.".into());
        }
        key.set_value(name, &file.to_string_lossy().into_owned())
            .map_err(|e| format!("Windows refused to save the font for the next sign-in ({e})."))
    }

    fn forget(&self, file: &Path) -> Result<(), String> {
        let Ok(key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, winreg::enums::KEY_ALL_ACCESS) else {
            return Ok(());
        };
        let names: Vec<String> = key
            .enum_values()
            .flatten()
            .map(|(n, _)| n)
            .filter(|n| key.get_value::<String, _>(n).is_ok_and(|v| same(&v, file)))
            .collect();
        for n in names {
            key.delete_value(&n)
                .map_err(|e| format!("Windows refused to remove the font's entry ({e})."))?;
        }
        Ok(())
    }

    fn remembered(&self, file: &Path) -> bool {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).is_ok_and(|key| {
            key.enum_values()
                .flatten()
                .any(|(n, _)| key.get_value::<String, _>(n).is_ok_and(|v| same(&v, file)))
        })
    }

    fn announce(&self) {
        // Posted, not sent, so one frozen program cannot hold this one up.
        // SAFETY: a broadcast with no pointers.
        let _ = unsafe { PostMessageW(Some(HWND_BROADCAST), WM_FONTCHANGE, WPARAM(0), LPARAM(0)) };
    }

    fn session(&self) -> String {
        // SAFETY: the token is closed before returning and the buffer matches its size.
        unsafe {
            let mut token = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return "unknown".into();
            }
            let mut stats = TOKEN_STATISTICS::default();
            let mut len = 0;
            let ok = GetTokenInformation(
                token,
                TokenStatistics,
                Some((&raw mut stats).cast()),
                size_of::<TOKEN_STATISTICS>() as u32,
                &mut len,
            );
            let _ = CloseHandle(token);
            if ok.is_err() {
                return "unknown".into();
            }
            format!("{:x}-{:x}", stats.AuthenticationId.HighPart, stats.AuthenticationId.LowPart)
        }
    }

    fn installed(&self) -> Vec<PathBuf> {
        let fonts = root().join("Fonts");
        let mut out = Vec::new();
        for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
            let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(KEY, KEY_READ) else { continue };
            for (name, _) in key.enum_values().flatten() {
                if let Ok(v) = key.get_value::<String, _>(&name)
                    && !v.is_empty()
                {
                    // `join` keeps a full path as it is.
                    out.push(fonts.join(v));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    fn folders(&self) -> Vec<PathBuf> {
        vec![root()]
    }
}
