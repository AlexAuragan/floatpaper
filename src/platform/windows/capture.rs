//! WASAPI shared-mode loopback capture on the default render endpoint.
//! Request 48 kHz mono float PCM with Windows' built-in format conversion.
use crate::audio::{Analyzer, Signals, BLOCK};
use anyhow::{bail, Context, Result};
use std::{
    ptr::null_mut,
    sync::{atomic::{AtomicBool, Ordering}, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Media::Audio::{
            eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
            MMDeviceEnumerator, AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY,
            AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
            AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX,
        },
        System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED},
    },
};

struct Com;
impl Com {
    fn new() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .context("Initialize WASAPI COM apartment")?;
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) { unsafe { CoUninitialize(); } }
}

struct Stream(IAudioClient);
impl Drop for Stream {
    fn drop(&mut self) {
        if let Err(e) = unsafe { self.0.Stop() } {
            eprintln!("Stop WASAPI capture: {e}");
        }
    }
}

// Packet ownership remains on the capture thread. Copy before ReleaseBuffer;
// never dereference the pointer on silent packets.
fn read_packet(client: &IAudioCaptureClient, samples: &mut Vec<f32>) -> Result<u32> {
    let mut data = null_mut();
    let mut frames = 0;
    let mut flags = 0;
    unsafe { client.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }
        .context("Read WASAPI packet")?;
    samples.clear();
    let result = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
        samples.resize(frames as usize, 0.0);
        Ok(())
    } else if frames == 0 {
        Ok(())
    } else if data.is_null() {
        Err(anyhow::anyhow!("WASAPI returned a null non-silent packet"))
    } else {
        // The requested format is mono float32. Use unaligned reads since the
        // API exposes a byte pointer, not a Rust f32 slice.
        for i in 0..frames as usize {
            samples.push(unsafe { data.cast::<f32>().add(i).read_unaligned() });
        }
        Ok(())
    };
    unsafe { client.ReleaseBuffer(frames) }.context("Release WASAPI packet")?;
    result?;
    Ok(flags)
}

struct Blocks {
    samples: [f32; BLOCK],
    used: usize,
}
impl Blocks {
    fn new() -> Self { Self { samples: [0.0; BLOCK], used: 0 } }
    fn push(&mut self, input: &[f32], mut process: impl FnMut(&[f32; BLOCK])) {
        for &sample in input {
            self.samples[self.used] = sample;
            self.used += 1;
            if self.used == BLOCK {
                process(&self.samples);
                self.used = 0;
            }
        }
    }
    fn clear(&mut self) { self.used = 0; }
}

pub(crate) fn capture(
    target: Option<&str>,
    sensitivity: f32,
    running: &AtomicBool,
    output: &Mutex<Signals>,
) -> Result<()> {
    let _com = Com::new()?;
    let enumerator: IMMDeviceEnumerator = unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }.context("Create WASAPI device enumerator")?;
    let device = match target {
        Some(id) => {
            let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
                .context("Open requested Windows playback endpoint")?
        }
        None => unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .context("Open default Windows playback endpoint")?,
    };
    let client: IAudioClient = unsafe { device.Activate(CLSCTX_ALL, None) }
        .context("Activate WASAPI audio client")?;
    let format = WAVEFORMATEX {
        wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
        nChannels: 1,
        nSamplesPerSec: 48_000,
        nAvgBytesPerSec: 48_000 * 4,
        nBlockAlign: 4,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM |
                AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            1_000_000, // 100 ms buffer, in 100 ns units; poll every 5 ms.
            0,
            &format,
            None,
        )
    }.context("Initialize WASAPI loopback (48 kHz mono float)")?;
    let capture: IAudioCaptureClient = unsafe { client.GetService() }
        .context("Get WASAPI capture service")?;
    unsafe { client.Start() }.context("Start WASAPI loopback")?;
    let _stream = Stream(client);
    let mut analyzer = Analyzer::new(sensitivity);
    let mut blocks = Blocks::new();
    let mut packet = Vec::new();
    let mut last_packet = Instant::now();
    let mut silence_at = last_packet;
    let silence = [0.0; BLOCK];
    let block_duration = Duration::from_secs_f64(BLOCK as f64 / 48_000.0);
    while running.load(Ordering::Acquire) {
        let mut received = false;
        while running.load(Ordering::Acquire) &&
            unsafe { capture.GetNextPacketSize() }.context("Query WASAPI packet size")? != 0
        {
            let flags = read_packet(&capture, &mut packet)?;
            if flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0 as u32 != 0 {
                blocks.clear();
                analyzer.reset();
            }
            blocks.push(&packet, |samples| {
                *output.lock().expect("audio mutex poisoned") = analyzer.process(samples);
            });
            received = true;
        }
        let now = Instant::now();
        if received {
            last_packet = now;
            silence_at = now;
        } else if now.duration_since(last_packet) >= Duration::from_millis(100) {
            // Some playback devices stop delivering packets while idle. Decay
            // the analyzer with zero samples instead of freezing its last signal.
            blocks.clear();
            while now.saturating_duration_since(silence_at) >= block_duration {
                *output.lock().expect("audio mutex poisoned") = analyzer.process(&silence);
                silence_at += block_duration;
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arbitrary_packet_sizes_preserve_block_boundaries() {
        let input: Vec<f32> = (0..BLOCK * 2 + 17).map(|i| i as f32).collect();
        let mut blocks = Blocks::new();
        let mut result = Vec::new();
        for packet in input.chunks(137) {
            blocks.push(packet, |block| result.extend_from_slice(block));
        }
        assert_eq!(result, input[..BLOCK * 2]);
        assert_eq!(blocks.used, 17);
        blocks.clear();
        assert_eq!(blocks.used, 0);
    }
}
