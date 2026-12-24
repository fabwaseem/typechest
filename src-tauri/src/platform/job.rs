// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Helpers live in a job object: they cannot outlive the app or use unlimited memory.
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::*;

pub struct Job(HANDLE);
// SAFETY: a job handle can be used from any thread.
unsafe impl Send for Job {}
// SAFETY: as above; no call here changes the handle itself.
unsafe impl Sync for Job {}

impl Job {
    pub fn new(memory_each: usize) -> Option<Self> {
        // SAFETY: plain calls; `info` is a valid structure for the length of the call.
        unsafe {
            let job = Job(CreateJobObjectW(None, None).ok()?);
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                | JOB_OBJECT_LIMIT_PROCESS_MEMORY
                | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
            info.ProcessMemoryLimit = memory_each;
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                size_of_val(&info) as u32,
            )
            .ok()?;
            Some(job)
        }
    }
    pub fn add(&self, child: &std::process::Child) {
        // SAFETY: the child's handle is open for as long as `child` exists.
        let _ = unsafe { AssignProcessToJobObject(self.0, HANDLE(child.as_raw_handle())) };
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle was created here and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
