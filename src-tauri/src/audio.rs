use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamConfig};

use crate::tinyasr_adapter;

struct RecordingSession {
    stop_tx: Sender<()>,
    handle: JoinHandle<Result<(Vec<f32>, u32), String>>,
}

pub struct AudioRecorder {
    session: Mutex<Option<RecordingSession>>,
}

impl AudioRecorder {
    pub fn new() -> Self {
        Self {
            session: Mutex::new(None),
        }
    }

    pub fn start(&self) -> Result<(), String> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| "Recorder mutex poisoned".to_string())?;
        if guard.is_some() {
            return Err("Already recording".into());
        }

        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();

        let handle = thread::Builder::new()
            .name("voxl-audio-capture".into())
            .spawn(move || capture_thread(ready_tx, stop_rx))
            .map_err(|e| format!("Failed to spawn audio capture thread: {e}"))?;

        match ready_rx.recv() {
            Ok(Ok(())) => {
                *guard = Some(RecordingSession { stop_tx, handle });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                let _ = handle.join();
                Err("Audio capture thread exited before starting".into())
            }
        }
    }

    /// Stops recording after keeping the microphone open for `tail_delay_ms`
    /// so the final spoken syllable and OS audio buffers are not clipped.
    /// Returns mono `f32` samples resampled to `16 kHz`.
    pub fn stop(&self, tail_delay_ms: u64) -> Result<Vec<f32>, String> {
        let session = {
            let mut guard = self
                .session
                .lock()
                .map_err(|_| "Recorder mutex poisoned".to_string())?;
            guard.take().ok_or_else(|| "Not recording".to_string())?
        };

        if tail_delay_ms > 0 {
            thread::sleep(Duration::from_millis(tail_delay_ms));
        }

        let _ = session.stop_tx.send(());
        let (raw_samples, sample_rate) = session
            .handle
            .join()
            .map_err(|_| "Audio capture thread panicked".to_string())??;

        Ok(tinyasr_adapter::resample(
            &raw_samples,
            sample_rate,
            tinyasr_adapter::TARGET_SAMPLE_RATE,
        ))
    }

    pub fn cancel(&self) {
        let session = self.session.lock().ok().and_then(|mut g| g.take());
        if let Some(session) = session {
            let _ = session.stop_tx.send(());
            let _ = session.handle.join();
        }
    }
}

fn capture_thread(
    ready_tx: Sender<Result<(), String>>,
    stop_rx: Receiver<()>,
) -> Result<(Vec<f32>, u32), String> {
    let host = cpal::default_host();
    let device = match host.default_input_device() {
        Some(d) => d,
        None => {
            let msg = "No default input microphone device found".to_string();
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let supported_config = match device.default_input_config() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Failed to read microphone config: {e}");
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let sample_format = supported_config.sample_format();
    let stream_config: StreamConfig = supported_config.into();
    let sample_rate = stream_config.sample_rate;
    let channels = stream_config.channels.max(1) as usize;

    let buffer: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::with_capacity(
        sample_rate as usize * 15,
    )));
    let buf_cb = Arc::clone(&buffer);

    let err_fn = |err| {
        eprintln!("[VoxL Audio] Stream error: {err}");
    };

    let stream_result = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            stream_config,
            move |data: &[f32], _| {
                if let Ok(mut guard) = buf_cb.lock() {
                    for frame in data.chunks(channels) {
                        let mono = frame.iter().copied().sum::<f32>() / frame.len().max(1) as f32;
                        guard.push(mono.clamp(-1.0, 1.0));
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            stream_config,
            move |data: &[i16], _| {
                if let Ok(mut guard) = buf_cb.lock() {
                    for frame in data.chunks(channels) {
                        let mono = frame
                            .iter()
                            .map(|&s| s as f32 / i16::MAX as f32)
                            .sum::<f32>()
                            / frame.len().max(1) as f32;
                        guard.push(mono.clamp(-1.0, 1.0));
                    }
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            stream_config,
            move |data: &[u16], _| {
                if let Ok(mut guard) = buf_cb.lock() {
                    for frame in data.chunks(channels) {
                        let mono = frame
                            .iter()
                            .map(|&s| (s as f32 - 32768.0) / 32768.0)
                            .sum::<f32>()
                            / frame.len().max(1) as f32;
                        guard.push(mono.clamp(-1.0, 1.0));
                    }
                }
            },
            err_fn,
            None,
        ),
        other => {
            let msg = format!("Unsupported microphone sample format: {other:?}");
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    let stream = match stream_result {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("Failed to build audio input stream: {e}");
            let _ = ready_tx.send(Err(msg.clone()));
            return Err(msg);
        }
    };

    if let Err(e) = stream.play() {
        let msg = format!("Failed to start audio input stream: {e}");
        let _ = ready_tx.send(Err(msg.clone()));
        return Err(msg);
    }

    let _ = ready_tx.send(Ok(()));

    let _ = stop_rx.recv();

    let _ = stream.pause();
    drop(stream);

    let samples = buffer
        .lock()
        .map(|mut g| std::mem::take(&mut *g))
        .unwrap_or_default();

    Ok((samples, sample_rate))
}

pub fn encode_wav_16k_mono_i16(samples: &[f32]) -> Vec<u8> {
    let sample_rate: u32 = tinyasr_adapter::TARGET_SAMPLE_RATE;
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate: u32 = sample_rate * num_channels as u32 * (bits_per_sample / 8) as u32;
    let block_align: u16 = num_channels * (bits_per_sample / 8);
    let data_len: u32 = (samples.len() * 2) as u32;
    let riff_len: u32 = 36 + data_len;

    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&num_channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_wav_header_and_length() {
        let samples = vec![0.0f32, 0.5, -0.5, 1.0, -1.0];
        let wav = encode_wav_16k_mono_i16(&samples);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        let data_size = u32::from_le_bytes(wav[40..44].try_into().unwrap());
        assert_eq!(data_size, (samples.len() * 2) as u32);
    }
}
