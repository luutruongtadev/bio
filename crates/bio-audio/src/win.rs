//! Thu âm hệ thống trên Windows bằng WASAPI process loopback (loại trừ chính app).
//!
//! Dùng ActivateAudioInterfaceAsync với AUDIOCLIENT_ACTIVATION_PARAMS ở chế độ
//! PROCESS_LOOPBACK / EXCLUDE_TARGET_PROCESS_TREE: mọi âm thanh của hệ thống
//! được thu TRỪ cây tiến trình của chính ứng dụng. Nhờ vậy không có tiếng vọng.
//!
//! Đầu ra chuẩn hoá về 16 kHz, mono, i16 (AUTOCONVERTPCM lo phần resample).

#![allow(clippy::missing_safety_doc)]

use crate::{AudioError, AudioSource, Pcm};
use crossbeam_channel::{bounded, Receiver, Sender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use windows::core::{implement, Interface, GUID, PCWSTR};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    eRender, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, AUDCLNT_SHAREMODE_SHARED, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK, AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize};
use windows::Win32::System::Com::{
    CoTaskMemFree, StructuredStorage::PROPVARIANT, BLOB, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcessId, SetEvent, WaitForSingleObject,
};

// Cờ luồng WASAPI (một số hằng không xuất ra crate nên khai báo trực tiếp).
const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;
const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;

const TARGET_RATE: u32 = 16_000;
const TARGET_CHANNELS: u16 = 1;
const BUFFER_SILENT: u32 = 0x2;

/// Handler hoàn tất cho ActivateAudioInterfaceAsync: chỉ báo hiệu "xong".
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ActivateHandler {
    done: HANDLE,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ActivateHandler_Impl {
    fn ActivateCompleted(
        &self,
        _op: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe {
            let _ = SetEvent(self.done);
        }
        Ok(())
    }
}

pub struct ProcessLoopbackSource {
    rx: Receiver<Pcm>,
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl ProcessLoopbackSource {
    pub fn new() -> Result<Self, AudioError> {
        // Process loopback cần Windows 10 build 19041+.
        if !win_build_at_least(19041) {
            return Err(AudioError::WindowsTooOld);
        }
        let (tx, rx) = bounded::<Pcm>(64);
        let running = Arc::new(AtomicBool::new(true));
        let run2 = running.clone();
        let handle = std::thread::Builder::new()
            .name("bio-audio-loopback".into())
            .spawn(move || {
                if let Err(e) = capture_loop(tx, run2) {
                    log::error!("thu âm dừng do lỗi: {e}");
                }
            })
            .map_err(|e| AudioError::Other(e.to_string()))?;
        Ok(Self {
            rx,
            running,
            handle: Some(handle),
        })
    }
}

impl AudioSource for ProcessLoopbackSource {
    fn samples(&self) -> Receiver<Pcm> {
        self.rx.clone()
    }
    fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ProcessLoopbackSource {
    fn drop(&mut self) {
        self.stop();
    }
}

fn win_build_at_least(build: u32) -> bool {
    use windows::Win32::System::SystemInformation::{GetVersionExW, OSVERSIONINFOW};
    unsafe {
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // GetVersionExW bị "lie" nếu không có manifest, nhưng dwBuildNumber vẫn đáng tin
        // để phân biệt mốc 19041 cho process loopback trong phần lớn trường hợp.
        if GetVersionExW(&mut info).is_ok() {
            return info.dwBuildNumber >= build;
        }
        true
    }
}

/// Kích hoạt IAudioClient cho process loopback, loại trừ cây tiến trình hiện tại.
unsafe fn activate_client() -> Result<IAudioClient, AudioError> {
    let pid = GetCurrentProcessId();

    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        ..Default::default()
    };
    params.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
        TargetProcessId: pid,
        ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
    };

    // Gói params vào PROPVARIANT dạng BLOB.
    let mut prop = PROPVARIANT::default();
    {
        let v = &mut prop.Anonymous.Anonymous;
        v.vt = windows::Win32::System::Variant::VT_BLOB;
        v.Anonymous.blob = BLOB {
            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
            pBlobData: &mut params as *mut _ as *mut u8,
        };
    }

    let done = CreateEventW(None, true, false, PCWSTR::null())
        .map_err(|e| AudioError::Activation(e.to_string()))?;
    let handler: IActivateAudioInterfaceCompletionHandler = ActivateHandler { done }.into();

    let mut op: Option<IActivateAudioInterfaceAsyncOperation> = None;
    ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&prop),
        &handler,
        &mut op,
    )
    .map_err(|e| AudioError::Activation(e.to_string()))?;

    // Chờ handler báo xong.
    WaitForSingleObject(done, 5_000);

    let op = op.ok_or_else(|| AudioError::Activation("không có operation".into()))?;
    let mut hr = windows::core::HRESULT(0);
    let mut iface: Option<windows::core::IUnknown> = None;
    op.GetActivateResult(&mut hr, &mut iface)
        .map_err(|e| AudioError::Activation(e.to_string()))?;
    hr.ok().map_err(|e| AudioError::Activation(e.to_string()))?;
    let client: IAudioClient = iface
        .ok_or_else(|| AudioError::Activation("không lấy được IAudioClient".into()))?
        .cast()
        .map_err(|e| AudioError::Activation(e.to_string()))?;
    Ok(client)
}

fn capture_loop(tx: Sender<Pcm>, running: Arc<AtomicBool>) -> Result<(), AudioError> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let result = capture_inner(&tx, &running);
        CoUninitialize();
        result
    }
}

unsafe fn capture_inner(tx: &Sender<Pcm>, running: &Arc<AtomicBool>) -> Result<(), AudioError> {
    let client = activate_client()?;

    // Định dạng đích: PCM 16-bit, 16 kHz, mono. AUTOCONVERTPCM lo resample.
    let fmt = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: TARGET_CHANNELS,
        nSamplesPerSec: TARGET_RATE,
        wBitsPerSample: 16,
        nBlockAlign: TARGET_CHANNELS * 2,
        nAvgBytesPerSec: TARGET_RATE * (TARGET_CHANNELS as u32) * 2,
        cbSize: 0,
    };

    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
        | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;

    client
        .Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            200_000, // 20ms * nhiều; đệm ~200ms (đơn vị 100ns => 200_000 = 20ms)
            0,
            &fmt,
            None,
        )
        .map_err(|e| AudioError::Activation(e.to_string()))?;

    let event = CreateEventW(None, false, false, PCWSTR::null())
        .map_err(|e| AudioError::Other(e.to_string()))?;
    client
        .SetEventHandle(event)
        .map_err(|e| AudioError::Other(e.to_string()))?;

    let capture: IAudioCaptureClient = client
        .GetService()
        .map_err(|e| AudioError::Other(e.to_string()))?;

    client
        .Start()
        .map_err(|e| AudioError::Other(e.to_string()))?;

    while running.load(Ordering::SeqCst) {
        if WaitForSingleObject(event, 200) != WAIT_OBJECT_0 {
            continue;
        }
        loop {
            let mut data: *mut u8 = std::ptr::null_mut();
            let mut frames: u32 = 0;
            let mut buf_flags: u32 = 0;
            if capture
                .GetBuffer(&mut data, &mut frames, &mut buf_flags, None, None)
                .is_err()
                || frames == 0
            {
                break;
            }
            if buf_flags & BUFFER_SILENT == 0 && !data.is_null() {
                let n = frames as usize * TARGET_CHANNELS as usize;
                let slice = std::slice::from_raw_parts(data as *const i16, n);
                // Không chặn thread thu: nếu kênh đầy thì bỏ khối (ưu tiên độ trễ thấp).
                let _ = tx.try_send(slice.to_vec());
            }
            let _ = capture.ReleaseBuffer(frames);
        }
    }

    let _ = client.Stop();
    Ok(())
}

// GUID của IAudioClient dùng trong ActivateAudioInterfaceAsync.
#[allow(dead_code)]
const IID_IAUDIOCLIENT: GUID = GUID::from_u128(0x1CB9AD4C_DBFA_4c32_B178_C2F568A703B2);
