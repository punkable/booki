//! The dock stays unelevated. Only explicit, confirmed actions may launch the
//! two pinned vendor installers. Never pass app settings to an elevated command.
use crate::pulse::Outcome;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::Duration,
};
#[cfg(not(test))]
use windows::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::Threading::{GetExitCodeProcess, WaitForSingleObject},
        UI::{
            Shell::{
                ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
};
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{HANDLE, HWND},
        Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW},
        Security::WinTrust::*,
        System::Com::CoCreateGuid,
    },
};
const AFX_URL:&str="https://international.download.nvidia.com/Windows/broadcast/sdk/AFX/2025-01-21_NVIDIA_AFX_SDK_Win_v1.6.1.2-GA_Ada.exe";
const AFX_SIZE: u64 = 706_540_584;
const AFX_SHA: &str = "7121f7c494318804812c61f60d93bac2f7bf723c616359b37a6d6f25ab752002";
const VB_SHA: &str = "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90";
const VB_EXE: &str = "VBCABLE_Setup_x64.exe";

fn ada() -> bool {
    for i in 0..64 {
        let mut device = DISPLAY_DEVICEW {
            cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut device, 0) }.as_bool() {
            break;
        }
        let name = String::from_utf16_lossy(&device.DeviceString);
        if name.contains("NVIDIA GeForce RTX 40") {
            return true;
        }
    }
    false
}
fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn lock(path: &Path) -> Option<File> {
    OpenOptions::new().read(true).share_mode(1).open(path).ok()
}
fn trusted(path: &Path, file: &File) -> bool {
    let name = wide(path);
    let mut item = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(name.as_ptr()),
        hFile: HANDLE(file.as_raw_handle()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut item },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let ok = WinVerifyTrust(
            HWND::default(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        ) == 0;
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            HWND::default(),
            &mut action,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        ok
    }
}

struct Package {
    dir: PathBuf,
    files: Vec<(PathBuf, File)>,
    cable: bool,
}
impl Drop for Package {
    fn drop(&mut self) {
        for (path, file) in self.files.drain(..) {
            drop(file);
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(&self.dir);
    }
}
impl Package {
    fn new(cable: bool) -> Option<Self> {
        let root = dirs::data_local_dir()?
            .join(env!("BOOKI_DATA"))
            .join("pulse-setup");
        fs::create_dir_all(&root).ok()?;
        let dir = root.join(format!("{:?}", unsafe { CoCreateGuid() }.ok()?));
        fs::create_dir(&dir).ok()?;
        Some(Self {
            dir,
            files: Vec::new(),
            cable,
        })
    }
    fn add(&mut self, name: &str, mut input: impl Read, size: u64, signature: bool) -> Option<()> {
        let path = self.dir.join(name);
        let mut out = File::create_new(&path).ok()?;
        let written = std::io::copy(&mut input.by_ref().take(size + 1), &mut out);
        let flushed = out.flush();
        drop(out);
        if written.ok() != Some(size) || flushed.is_err() {
            let _ = fs::remove_file(&path);
            return None;
        }
        let file = lock(&path)?;
        self.files.push((path.clone(), file));
        if signature && !trusted(&path, &self.files.last()?.1) {
            return None;
        }
        Some(())
    }
    fn afx() -> Option<Self> {
        let agent = crate::reach::agent(
            ureq::Agent::config_builder()
                .max_redirects(0)
                .timeout_connect(Some(Duration::from_secs(12)))
                .timeout_global(Some(Duration::from_secs(600)))
                .build(),
        );
        let mut response = agent.get(AFX_URL).call().ok()?;
        if !response.status().is_success() {
            return None;
        }
        let mut pack = Self::new(false)?;
        pack.add(
            "NVIDIA_Audio_Effects.exe",
            response.body_mut().as_reader(),
            AFX_SIZE,
            false,
        )?;
        let (path, file) = pack.files.first_mut()?;
        let mut hash = Sha256::new();
        std::io::copy(file, &mut hash).ok()?;
        if format!("{:x}", hash.finalize()) != AFX_SHA || !trusted(path, file) {
            return None;
        }
        Some(pack)
    }
    fn vb() -> Option<Self> {
        let path = crate::media_update::prepare_cable()?;
        let mut bytes = Vec::new();
        lock(&path)?.take(1_324_681).read_to_end(&mut bytes).ok()?;
        if format!("{:x}", Sha256::digest(&bytes)) != VB_SHA {
            return None;
        }
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
        let mut pack = Self::new(true)?;
        if archive.len() != 31 {
            return None;
        }
        for i in 0..archive.len() {
            let entry = archive.by_index(i).ok()?;
            let name = entry.name().ok()?.into_owned();
            if !entry.is_file()
                || !name
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x))
                || name.starts_with('.')
                || entry.size() > 1_000_000
            {
                return None;
            }
            let size = entry.size();
            let mut data = Vec::new();
            entry.take(size + 1).read_to_end(&mut data).ok()?;
            if data.len() as u64 != size {
                return None;
            }
            pack.add(
                &name,
                data.as_slice(),
                size,
                matches!(
                    name.as_str(),
                    VB_EXE | "vbaudio_cable64_win10.cat" | "VBCABLE_ControlPanel.exe"
                ),
            )?;
            let mut stored = Vec::new();
            (&pack.files.last()?.1)
                .take(size + 1)
                .read_to_end(&mut stored)
                .ok()?;
            if stored != data {
                return None;
            }
        }
        Some(pack)
    }
    #[cfg(not(test))]
    fn launch(&self) -> Outcome {
        let exe = self.dir.join(if self.cable {
            VB_EXE
        } else {
            "NVIDIA_Audio_Effects.exe"
        });
        if !self.files.iter().any(|(p, _)| p == &exe) {
            return Outcome::DownloadFailed;
        }
        let name = wide(&exe);
        let dir = wide(&self.dir);
        let mut req = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(name.as_ptr()),
            lpDirectory: PCWSTR(dir.as_ptr()),
            lpParameters: if self.cable {
                w!("-i -h")
            } else {
                PCWSTR::null()
            },
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        unsafe {
            let _com = crate::win::audio::AudioRuntime::new();
            if ShellExecuteExW(&mut req).is_err() || req.hProcess.is_invalid() {
                return Outcome::Cancelled;
            }
            let mut status = 0;
            let done = WaitForSingleObject(req.hProcess, u32::MAX) == WAIT_OBJECT_0
                && GetExitCodeProcess(req.hProcess, &mut status).is_ok();
            let _ = CloseHandle(req.hProcess);
            if !done || !matches!(status, 0 | 3010) {
                return Outcome::InstallFailed;
            }
        }
        if self.cable {
            Outcome::Restart
        } else {
            Outcome::Recheck
        }
    }
}
pub(crate) fn install(cable: bool) -> Outcome {
    if !cfg!(target_arch = "x86_64") || (!cable && !ada()) {
        return Outcome::Unsupported;
    }
    let allowed = || {
        if cable {
            matches!(
                crate::pulse::RESULTS
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())[0],
                Some(Outcome::Passed(_))
            ) && crate::pulse::run("audio") == Outcome::CableMissing
        } else {
            crate::pulse::run("afx") == Outcome::Missing
        }
    };
    if !allowed() {
        return Outcome::Recheck;
    }
    let Some(pack) = (if cable { Package::vb() } else { Package::afx() }) else {
        return Outcome::DownloadFailed;
    };
    if !allowed() {
        return Outcome::Recheck;
    }
    #[cfg(test)]
    {
        drop(pack);
        Outcome::Recheck
    }
    #[cfg(not(test))]
    pack.launch()
}

#[cfg(test)]
#[test]
#[ignore = "hosted package checks without launching any installers"]
fn pulse_vendor_packages() {
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    assert_eq!(
        Package::vb().expect("trusted cable package").files.len(),
        31
    );
    assert_eq!(
        Package::afx()
            .expect("trusted Ada audio package")
            .files
            .len(),
        1
    );
}
