pub fn waveform_peaks(samples: &[i16], channels: usize, buckets: usize) -> Vec<f32> {
    if samples.is_empty() || buckets == 0 {
        return Vec::new();
    }
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    if frames == 0 {
        return vec![0.0; buckets];
    }
    let mut peaks = Vec::with_capacity(buckets);
    for b in 0..buckets {
        let start = b * frames / buckets;
        let end = ((b + 1) * frames / buckets).max(start + 1).min(frames);
        let mut max_amp = 0i32;
        for f in start..end {
            let base = f * ch;
            for c in 0..ch {
                if let Some(&s) = samples.get(base + c) {
                    let amp = (s as i32).abs();
                    if amp > max_amp {
                        max_amp = amp;
                    }
                }
            }
        }
        peaks.push((max_amp as f32 / 32768.0).clamp(0.0, 1.0));
    }
    peaks
}

pub fn detect_beats_ms(samples: &[i16], sample_rate: u32, channels: usize) -> Vec<i32> {
    const WINDOW: usize = 1024;
    const HOP: usize = 512;
    const MIN_GAP_MS: i32 = 180;
    const HISTORY: usize = 16;

    if samples.is_empty() || sample_rate == 0 {
        return Vec::new();
    }
    let ch = channels.max(1);
    let frames = samples.len() / ch;
    if frames < WINDOW {
        return Vec::new();
    }

    let mut energies = Vec::with_capacity((frames - WINDOW) / HOP + 1);
    let mut pos = 0usize;
    while pos + WINDOW <= frames {
        let mut sum = 0.0f64;
        for f in pos..(pos + WINDOW) {
            let base = f * ch;
            let mut mono = 0.0f64;
            for c in 0..ch {
                mono += samples[base + c] as f64;
            }
            mono /= ch as f64 * 32768.0;
            sum += mono * mono;
        }
        energies.push((sum / WINDOW as f64).sqrt());
        pos += HOP;
    }

    if energies.len() < 3 {
        return Vec::new();
    }

    let mut flux = vec![0.0f64; energies.len()];
    for i in 1..energies.len() {
        let diff = energies[i] - energies[i - 1];
        flux[i] = if diff > 0.0 { diff } else { 0.0 };
    }

    let mut beats = Vec::new();
    let mut last_ms = -MIN_GAP_MS;
    for i in 1..(flux.len() - 1) {
        let cur = flux[i];
        if cur <= 0.02 || cur < flux[i - 1] || cur <= flux[i + 1] {
            continue;
        }
        let lo = i.saturating_sub(HISTORY);
        let hi = (i + HISTORY + 1).min(flux.len());
        let mut local = Vec::with_capacity(hi - lo);
        for &v in &flux[lo..hi] {
            local.push(v);
        }
        local.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let median = local[local.len() / 2];
        let mean = local.iter().sum::<f64>() / local.len() as f64;
        let threshold = (median.max(mean) * 1.8).max(0.03);
        if cur >= threshold {
            let frame_idx = i * HOP + WINDOW / 2;
            let ms = (frame_idx as f64 * 1000.0 / sample_rate as f64).round() as i32;
            if ms - last_ms >= MIN_GAP_MS {
                beats.push(ms);
                last_ms = ms;
            }
        }
    }
    beats
}
