//! ORT session memory-floor probe (ORD-215 / T219) — one lever per process.
//!
//! The G3 re-baseline (D0364) asks for the engine floor to be measured per lever on this host:
//! the ONNX Runtime session's RSS after the session is dropped, for a CPU-pinned session, an
//! arena-off session, a single intra-op thread, and spin-wait off. Each lever is measured in
//! its own process so the baseline is clean; the driver script (`eval/semantic/floor_probe.sh`)
//! collects the JSON lines into `benches/results/engine-floors.json`.
//!
//! ```sh
//! cargo run --release -p codex-index --example mem_probe -- \
//!     --lever cpu-noarena --model /Volumes/ext/models/bge-small-en-v1.5/model.onnx
//! ```

use ort::environment::Environment;
use ort::memory::DeviceType;
use ort::session::Session;
use ort::value::Tensor;

const LEVERS: [&str; 6] = [
    "auto",
    "cpu",
    "cpu-noarena",
    "cpu-threads1",
    "cpu-threads1-nospin",
    "cpu-noarena-threads1-nospin",
];

fn rss_kb() -> u64 {
    let pid = std::process::id().to_string();
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output();
    out.ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn cpu_devices(env: &Environment) -> Vec<ort::device::Device<'_>> {
    env.devices()
        .filter(|device| device.hardware_device().ty() == DeviceType::CPU)
        .collect()
}

fn arena_off() -> Vec<(String, String)> {
    vec![(
        "CPUExecutionProvider.use_arena".to_string(),
        "0".to_string(),
    )]
}

fn build(
    env: &Environment,
    lever: &str,
    model: &str,
) -> Result<Session, Box<dyn std::error::Error>> {
    let base = Session::builder(env)?;
    let mut builder = match lever {
        "auto" => base.with_intra_threads(4)?,
        "cpu" => base
            .with_intra_threads(4)?
            .with_devices(cpu_devices(env), None)?,
        "cpu-noarena" => {
            let options = arena_off();
            base.with_intra_threads(4)?
                .with_devices(cpu_devices(env), Some(&options))?
        }
        "cpu-threads1" => base
            .with_intra_threads(1)?
            .with_devices(cpu_devices(env), None)?,
        "cpu-threads1-nospin" => base
            .with_intra_threads(1)?
            .with_intra_op_spinning(false)?
            .with_devices(cpu_devices(env), None)?,
        "cpu-noarena-threads1-nospin" => {
            let options = arena_off();
            base.with_intra_threads(1)?
                .with_intra_op_spinning(false)?
                .with_devices(cpu_devices(env), Some(&options))?
        }
        other => return Err(format!("unknown lever {other:?} (one of {LEVERS:?})").into()),
    };
    Ok(builder.commit_from_file(model)?)
}

fn run_once(session: &mut Session) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let seq = 8i64;
    let ids = Tensor::from_array((
        vec![1i64, seq],
        vec![101i64, 2023, 2003, 1037, 2182, 102, 102, 102],
    ))?;
    let mask = Tensor::from_array((vec![1i64, seq], vec![1i64; 8]))?;
    let has_type_ids = session
        .inputs()
        .iter()
        .any(|input| input.name() == "token_type_ids");
    let outputs = if has_type_ids {
        let type_ids = Tensor::from_array((vec![1i64, seq], vec![0i64; 8]))?;
        session.run(ort::inputs![
            "input_ids" => ids,
            "attention_mask" => mask,
            "token_type_ids" => type_ids
        ])?
    } else {
        session.run(ort::inputs!["input_ids" => ids, "attention_mask" => mask])?
    };
    let (_, data) = outputs[0].try_extract_tensor::<f32>()?;
    Ok(data.iter().take(384).copied().collect())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut lever = String::new();
    let mut model = String::new();
    let mut json_path: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lever" => lever = args.next().ok_or("--lever needs a value")?,
            "--model" => model = args.next().ok_or("--model needs a value")?,
            "--json" => json_path = Some(args.next().ok_or("--json needs a value")?),
            other => return Err(format!("unknown argument {other:?}").into()),
        }
    }
    if lever.is_empty() || model.is_empty() {
        return Err("usage: mem_probe --lever <name> --model <model.onnx> [--json <path>]".into());
    }

    let env = ort::environment::init().build()?;
    let baseline_kb = rss_kb();
    let mut session = build(&env, &lever, &model)?;
    let values = run_once(&mut session)?;
    let loaded_kb = rss_kb();
    drop(session);
    std::thread::sleep(std::time::Duration::from_secs(2));
    let after_kb = rss_kb();

    let report = serde_json::json!({
        "schema": "codex-engine-floors-v1",
        "lever": lever,
        "model": model,
        "checksum": values.iter().take(4).map(|v| (f64::from(*v) * 1000.0).round() / 1000.0).collect::<Vec<f64>>(),
        "rss_kb": {"baseline": baseline_kb, "loaded": loaded_kb, "after_drop": after_kb},
        "rss_mb": {
            "baseline": baseline_kb as f64 / 1024.0,
            "loaded": loaded_kb as f64 / 1024.0,
            "after_drop": after_kb as f64 / 1024.0,
        },
        "retained_mb": (after_kb.saturating_sub(baseline_kb)) as f64 / 1024.0,
    });
    let text = serde_json::to_string_pretty(&report)?;
    if let Some(path) = json_path {
        std::fs::write(path, &text)?;
    }
    println!("{text}");
    Ok(())
}
