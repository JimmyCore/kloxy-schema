//! A recording: level, speech length, trimming and WAV.

/// Mono recording, values −1.0 … 1.0.
#[derive(Clone, Debug, Default)]
pub struct Audio {
    pub sample_rate: u32,
    pub samples: Vec<f32>,
}

impl Audio {
    pub fn seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f32 / self.sample_rate as f32
        }
    }

    /// Highest amplitude (0 … 1). Near 0 = the microphone gives no sound (muted, wrong device).
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    /// How many seconds of the recording are clearly louder than the noise floor, so
    /// probably contain speech. Windows of 20 ms; threshold = 4x noise floor
    /// (20 % quantile of the windows), at least -42 dBFS.
    pub fn voiced_seconds(&self) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        let n = (self.sample_rate as usize / 50).max(1);
        let mut frames: Vec<f32> = self.samples.chunks(n).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        if frames.is_empty() {
            return 0.0;
        }
        let above = {
            let mut sorted = frames.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            (sorted[sorted.len() / 5] * 4.0).max(0.008)
        };
        frames.retain(|r| *r > above);
        frames.len() as f32 * n as f32 / self.sample_rate as f32
    }

    /// Cuts silence at the start and end (with some margin), so recognition only gets speech.
    /// Without recognisable speech the recording stays as it is.
    pub fn trimmed(&self) -> Audio {
        if self.sample_rate == 0 || self.samples.is_empty() {
            return self.clone();
        }
        let n = (self.sample_rate as usize / 50).max(1);
        let frames: Vec<f32> = self.samples.chunks(n).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let mut sorted = frames.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let above = (sorted[sorted.len() / 5] * 4.0).max(0.008);
        let (Some(first), Some(last)) = (frames.iter().position(|r| *r > above), frames.iter().rposition(|r| *r > above)) else {
            return self.clone();
        };
        let pad_before = self.sample_rate as usize * 3 / 10;
        let pad_after = self.sample_rate as usize / 2;
        let a = (first * n).saturating_sub(pad_before);
        let b = ((last + 1) * n + pad_after).min(self.samples.len());
        Audio { sample_rate: self.sample_rate, samples: self.samples[a..b].to_vec() }
    }

    /// 16-bit PCM WAV, which all recognition services accept.
    pub fn to_wav(&self) -> Vec<u8> {
        let data_len = (self.samples.len() * 2) as u32;
        let mut b = Vec::with_capacity(44 + data_len as usize);
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data_len).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes()); // PCM
        b.extend_from_slice(&1u16.to_le_bytes()); // mono
        b.extend_from_slice(&self.sample_rate.to_le_bytes());
        b.extend_from_slice(&(self.sample_rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&data_len.to_le_bytes());
        for s in &self.samples {
            b.extend_from_slice(&((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
        }
        b
    }
}
