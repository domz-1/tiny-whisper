use std::env;
use std::fs;
use std::process;

fn read_pcm16_wav_mono_16k(path: &str) -> Result<Vec<f32>, String> {
    let data = fs::read(path).map_err(|e| format!("failed to read {path}: {e}"))?;
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("expected a WAV file".into());
    }
    let mut pos = 12;
    let mut channels: u16 = 1;
    let mut bits_per_sample: u16 = 16;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        pos += 8;
        if pos + size > data.len() {
            break;
        }
        if id == b"fmt " && size >= 16 {
            channels = u16::from_le_bytes([data[pos + 2], data[pos + 3]]);
            bits_per_sample = u16::from_le_bytes([data[pos + 14], data[pos + 15]]);
        } else if id == b"data" {
            if bits_per_sample != 16 {
                return Err(format!("expected 16-bit PCM WAV, got {bits_per_sample}-bit"));
            }
            let frame_bytes = (channels as usize) * 2;
            let mut samples = Vec::with_capacity(size / frame_bytes);
            let mut i = pos;
            while i + frame_bytes <= pos + size {
                let s = i16::from_le_bytes([data[i], data[i + 1]]) as f32 / 32768.0;
                samples.push(s);
                i += frame_bytes;
            }
            return Ok(samples);
        }
        pos += size + (size & 1);
    }
    Err("no data chunk found in WAV".into())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: tinyasr <model.tzf> <silero_vad.onnx> <lang> <audio.wav>");
        process::exit(2);
    }
    let model_path = &args[1];
    let vad_path = &args[2];
    let lang = &args[3];
    let wav_path = &args[4];

    let asr_bytes = fs::read(model_path).unwrap_or_else(|e| {
        eprintln!("error reading model: {e}");
        process::exit(1);
    });
    let vad_bytes = fs::read(vad_path).unwrap_or_else(|e| {
        eprintln!("error reading vad: {e}");
        process::exit(1);
    });
    let pcm = read_pcm16_wav_mono_16k(wav_path).unwrap_or_else(|e| {
        eprintln!("error reading wav: {e}");
        process::exit(1);
    });

    let models = tinyasr::Models::load(tinyasr::Files {
        asr: &asr_bytes,
        vad: &vad_bytes,
    })
    .unwrap_or_else(|e| {
        eprintln!("error loading models: {e}");
        process::exit(1);
    });

    let mut session = tinyasr::Session::new(&models, lang, Default::default()).unwrap_or_else(|e| {
        eprintln!("error creating session: {e}");
        process::exit(1);
    });

    let mut out = String::new();
    for event in session.push(&pcm).into_iter().chain(session.finish()) {
        if let tinyasr::Event::Commit(words) = event {
            for w in words {
                if !out.is_empty() && !w.join {
                    out.push(' ');
                }
                out.push_str(&w.text);
            }
        }
    }
    println!("{}", out.trim());
}
