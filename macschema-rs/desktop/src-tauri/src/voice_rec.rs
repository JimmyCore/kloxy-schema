//! Mikrofonaufnahme (cpal): Standard-Eingabegerät, beliebige Abtastrate und Kanalzahl des Geräts → Mono → 16 kHz.
//! Aus `msedit/voice/capture.rs` übernommen; die Rechnung (Mono-Mischung, Umrechnung, Pegel) liegt getestet im Kern
//! (`mscore::ai::voice`). Der Strom (`cpal::Stream`) ist nicht überall `Send`; er lebt in einem eigenen Aufnahme-Thread,
//! der ihn baut, laufen lässt und beim Stoppen wieder abbaut. Die Hülle sieht nur `Recorder` (Pegel, Dauer, Fehler, `finish`).
//! Die Geräteanbindung braucht ein Mikrofon und ist deshalb nur von Hand zu prüfen.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use mscore::ai::voice::{downmix_into, resample, rms, Audio, TARGET_RATE};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Shared {
    /// Mono-Samples in der Abtastrate des Geräts
    samples: Mutex<Vec<f32>>,
    /// Effektivwert des letzten Blocks (f32-Bits)
    level: AtomicU32,
    stop: AtomicBool,
    /// Höchstdauer erreicht: weitere Samples werden verworfen
    full: AtomicBool,
    error: Mutex<Option<String>>,
}

pub struct Recorder {
    shared: Arc<Shared>,
    handle: Option<std::thread::JoinHandle<()>>,
    rate: u32,
}

/// Erklärung für den Nutzer statt der rohen Fehlermeldung des Audiosystems.
fn explain(e: &cpal::Error) -> String {
    use cpal::ErrorKind as K;
    match e.kind() {
        K::DeviceNotAvailable | K::HostUnavailable => "Kein Mikrofon gefunden. Mikrofon anschliessen oder in den Windows-Einstellungen als Eingabegerät wählen.".into(),
        K::PermissionDenied => "Der Zugriff auf das Mikrofon ist gesperrt. In den Windows-Einstellungen unter Datenschutz > Mikrofon den Zugriff für Desktop-Apps erlauben.".into(),
        K::DeviceBusy => "Das Mikrofon wird gerade von einem anderen Programm benutzt.".into(),
        K::UnsupportedConfig => format!("Das Mikrofon unterstützt das Audioformat nicht ({e})."),
        _ => format!("Mikrofon: {e}"),
    }
}

/// Meldungen des Audiosystems, die eine laufende Aufnahme nicht stören.
fn harmless(e: &cpal::Error) -> bool {
    use cpal::ErrorKind as K;
    matches!(e.kind(), K::DeviceChanged | K::Xrun | K::RealtimeDenied)
}

fn build<T>(device: &cpal::Device, config: cpal::StreamConfig, shared: Arc<Shared>, max_samples: usize) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let err_shared = shared.clone();
    let mut tmp: Vec<f32> = Vec::new();
    let mut mono: Vec<f32> = Vec::new();
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            tmp.clear();
            tmp.extend(data.iter().map(|s| f32::from_sample(*s)));
            mono.clear();
            downmix_into(&tmp, channels, &mut mono);
            shared.level.store(rms(&mono).to_bits(), Ordering::Relaxed);
            if let Ok(mut v) = shared.samples.lock() {
                let room = max_samples.saturating_sub(v.len());
                if mono.len() >= room {
                    shared.full.store(true, Ordering::Relaxed);
                }
                v.extend_from_slice(&mono[..mono.len().min(room)]);
            }
        },
        move |e: cpal::Error| {
            if !harmless(&e) {
                if let Ok(mut slot) = err_shared.error.lock() {
                    slot.get_or_insert_with(|| explain(&e));
                }
            }
        },
        None,
    )
}

fn open_stream(shared: &Arc<Shared>, max_seconds: f32) -> Result<(cpal::Stream, u32), String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or_else(|| "Kein Mikrofon gefunden. Mikrofon anschliessen oder in den Windows-Einstellungen als Eingabegerät wählen.".to_string())?;
    let supported = device.default_input_config().map_err(|e| explain(&e))?;
    let rate = supported.sample_rate();
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let max_samples = (max_seconds * rate as f32) as usize;
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, shared.clone(), max_samples),
        SampleFormat::I16 => build::<i16>(&device, config, shared.clone(), max_samples),
        SampleFormat::U16 => build::<u16>(&device, config, shared.clone(), max_samples),
        SampleFormat::I32 => build::<i32>(&device, config, shared.clone(), max_samples),
        SampleFormat::I8 => build::<i8>(&device, config, shared.clone(), max_samples),
        SampleFormat::U8 => build::<u8>(&device, config, shared.clone(), max_samples),
        SampleFormat::F64 => build::<f64>(&device, config, shared.clone(), max_samples),
        other => return Err(format!("Das Mikrofon liefert ein nicht unterstütztes Format ({other}).")),
    }
    .map_err(|e| explain(&e))?;
    stream.play().map_err(|e| explain(&e))?;
    Ok((stream, rate))
}

impl Recorder {
    /// Öffnet das Standard-Mikrofon und beginnt mit der Aufnahme. Fehler sind fertige deutsche Sätze.
    pub fn start(max_seconds: f32) -> Result<Recorder, String> {
        let shared = Arc::new(Shared {
            samples: Mutex::new(Vec::with_capacity(48_000 * 4)),
            level: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            full: AtomicBool::new(false),
            error: Mutex::new(None),
        });
        let (tx, rx) = mpsc::channel::<Result<u32, String>>();
        let sh = shared.clone();
        let handle = std::thread::Builder::new()
            .name("sprache-aufnahme".into())
            .spawn(move || match open_stream(&sh, max_seconds) {
                Ok((stream, rate)) => {
                    let _ = tx.send(Ok(rate));
                    while !sh.stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(15));
                    }
                    drop(stream);
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                }
            })
            .map_err(|e| format!("Aufnahme konnte nicht gestartet werden: {e}"))?;
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(rate)) => Ok(Recorder { shared, handle: Some(handle), rate }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                shared.stop.store(true, Ordering::Relaxed);
                Err("Das Mikrofon antwortet nicht. In den Windows-Einstellungen prüfen, ob es freigegeben ist.".into())
            }
        }
    }

    /// Effektivwert des letzten Blocks, 0 … 1.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// Bisher aufgenommene Dauer in Sekunden.
    pub fn recorded_seconds(&self) -> f32 {
        self.shared.samples.lock().map(|v| v.len() as f32 / self.rate.max(1) as f32).unwrap_or(0.0)
    }

    /// Höchstdauer erreicht.
    pub fn is_full(&self) -> bool {
        self.shared.full.load(Ordering::Relaxed)
    }

    /// Fehler des Audiosystems während der Aufnahme (Gerät abgezogen …).
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    fn stop_thread(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }

    /// Beendet die Aufnahme und liefert sie als Mono mit 16 kHz.
    pub fn finish(mut self) -> Audio {
        self.stop_thread();
        let raw = self.shared.samples.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
        Audio { sample_rate: TARGET_RATE, samples: resample(&raw, self.rate, TARGET_RATE) }
    }

    /// Verwirft die Aufnahme.
    pub fn cancel(mut self) {
        self.stop_thread();
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // der Strom darf nie weiterlaufen, auch wenn die Aufnahme verloren geht
        self.stop_thread();
    }
}
