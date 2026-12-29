//! Tiny test-only PCM verifier for the native A1 PulseAudio monitor capture.
//! Uses only std; compiled by `scripts/native_a1_probe.sh` with `rustc`.

use std::fs;
use std::process::ExitCode;

fn rms_peak(samples: &[i16]) -> (f64, i32, usize) {
    if samples.is_empty() {
        return (0.0, 0, 0);
    }
    let mut sum_sq = 0.0f64;
    let mut peak = 0i32;
    let mut nonzero = 0usize;
    for &sample in samples {
        let value = i32::from(sample);
        sum_sq += f64::from(value) * f64::from(value);
        peak = peak.max(value.abs());
        if value != 0 {
            nonzero += 1;
        }
    }
    ((sum_sq / samples.len() as f64).sqrt(), peak, nonzero)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!(
            "usage: {} <raw_s16le_mono> <sample_rate> <leading_ms> <trailing_ms>",
            args.first().map(String::as_str).unwrap_or("a1_pcm_stats")
        );
        return ExitCode::from(2);
    }
    let path = &args[1];
    let sample_rate: usize = match args[2].parse() {
        Ok(value) if value > 0 => value,
        _ => {
            eprintln!("a1_pcm_stats: invalid sample rate");
            return ExitCode::from(2);
        }
    };
    let leading_ms: usize = args[3].parse().unwrap_or(300);
    let trailing_ms: usize = args[4].parse().unwrap_or(500);
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("a1_pcm_stats: cannot read {path}: {error}");
            return ExitCode::from(1);
        }
    };
    let samples: Vec<i16> = bytes
        .chunks_exact(2)
        .map(|chunk| i16::from_le_bytes([chunk[0], chunk[1]]))
        .collect();
    if samples.is_empty() {
        eprintln!("a1_pcm_stats: empty capture {path}");
        return ExitCode::from(1);
    }
    let leading_len = (sample_rate * leading_ms / 1000).min(samples.len());
    let trailing_len = (sample_rate * trailing_ms / 1000).min(samples.len());
    let leading = &samples[..leading_len];
    let trailing = &samples[samples.len() - trailing_len..];
    let middle = &samples[leading_len..samples.len() - trailing_len];
    let (leading_rms, leading_peak, leading_nonzero) = rms_peak(leading);
    let (middle_rms, middle_peak, middle_nonzero) = rms_peak(middle);
    let (trailing_rms, trailing_peak, trailing_nonzero) = rms_peak(trailing);
    let total_ms = samples.len() as f64 * 1000.0 / sample_rate as f64;
    println!(
        "pcm_stats file={path} samples={} duration_ms={total_ms:.1} leading_ms={leading_ms} trailing_ms={trailing_ms} \
leading_rms={leading_rms:.1} leading_peak={leading_peak} leading_nonzero={leading_nonzero} \
middle_rms={middle_rms:.1} middle_peak={middle_peak} middle_nonzero={middle_nonzero} \
trailing_rms={trailing_rms:.1} trailing_peak={trailing_peak} trailing_nonzero={trailing_nonzero}",
        samples.len()
    );
    // Capture proves silence before press, strong preview signal while held,
    // and zero/near-zero PCM after native focus loss while the key remains held.
    let ok = leading_peak <= 64
        && trailing_peak <= 64
        && middle_peak >= 512
        && middle_nonzero > sample_rate / 10;
    if !ok {
        eprintln!(
            "a1_pcm_stats: FAIL expected leading_peak<=64, trailing_peak<=64, middle_peak>=512, middle_nonzero>{}, got leading_peak={leading_peak} middle_peak={middle_peak} middle_nonzero={middle_nonzero} trailing_peak={trailing_peak}",
            sample_rate / 10
        );
        return ExitCode::from(1);
    }
    println!("pcm_stats: PASS");
    ExitCode::SUCCESS
}
