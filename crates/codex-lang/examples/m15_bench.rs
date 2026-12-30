//! T118 in-process bench for the M1.5 exit script: parse-only and parse+evaluate timings with a
//! fake host (no process spawn, no OS writes), plus an evaluator step-rate measurement. Release
//! mode only; `benches/m15_bench.sh` invokes this and stores the JSON line.

use std::env;
use std::path::PathBuf;
use std::time::Instant;

use codex_lang::{
    AssignOp, Ctx, EvalBudget, EvalError, ExternalOutput, Host, WriteOutcome, evaluate_program,
    parse,
};
use codex_proto::DataValue;

/// The fake `bin.ls -l <dir>` listing: the same six-file fixture the CLI test builds.
const LISTING: &str = "\
total 48
-rw-r--r--  1 bench  staff   10 Dec 30 12:00 small.log
-rw-r--r--  1 bench  staff   30 Dec 30 12:00 spaced name.log
-rw-r--r--  1 bench  staff   60 Dec 30 12:00 large.log
-rw-r--r--  1 bench  staff  100 Dec 30 12:00 biggest.log
-rw-r--r--  1 bench  staff    5 Dec 30 12:00 tiny.txt
-rw-r--r--  1 bench  staff  200 Dec 30 12:00 medium.txt
";

#[derive(Debug)]
struct BenchHost;

impl Host for BenchHost {
    fn run_external(
        &mut self,
        _bin: &str,
        _argv: &[String],
        _stdin: Option<&[u8]>,
    ) -> Result<ExternalOutput, EvalError> {
        Ok(ExternalOutput {
            status: 0,
            stdout: LISTING.as_bytes().to_vec(),
            stderr: Vec::new(),
        })
    }

    fn write_cell(
        &mut self,
        _addr: &str,
        _op: AssignOp,
        _value: &DataValue,
    ) -> Result<WriteOutcome, EvalError> {
        Ok(WriteOutcome::Committed)
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = (sorted.len() - 1) as f64 * fraction;
    let low = position.floor() as usize;
    let high = (low + 1).min(sorted.len() - 1);
    let weight = position - low as f64;
    sorted[low] + (sorted[high] - sorted[low]) * weight
}

fn stats(mut samples: Vec<f64>) -> serde_json::Value {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let round = |value: f64| (value * 100.0).round() / 100.0;
    serde_json::json!({
        "min": round(samples[0]),
        "p50": round(percentile(&samples, 0.50)),
        "p95": round(percentile(&samples, 0.95)),
        "p99": round(percentile(&samples, 0.99)),
        "max": round(*samples.last().unwrap_or(&0.0)),
    })
}

fn fresh_ctx(source: &str) -> Result<Ctx, String> {
    let mut ctx = Ctx::with_budget_and_config(
        EvalBudget::default(),
        Some(PathBuf::from("/nonexistent/codex-bench-config")),
    );
    ctx.set_source(source);
    ctx.set_host(Box::new(BenchHost));
    ctx.set_script_args(&["/bench/listing".to_string()])
        .map_err(|err| format!("set_script_args: {}", err.message))?;
    Ok(ctx)
}

fn evaluate(source: &str) -> Result<(u64, usize), String> {
    let program = parse(source).map_err(|err| format!("parse: {err:?}"))?;
    let mut ctx = fresh_ctx(source)?;
    let outcome = evaluate_program(&program, &mut ctx);
    if let Some(err) = outcome.error {
        return Err(format!("evaluate: {}", err.message));
    }
    Ok((ctx.meter().steps(), ctx.meter().heap_used()))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let script_path = args
        .next()
        .ok_or_else(|| "usage: m15_bench <script.codex> [--iterations N]".to_string())?;
    let mut iterations = 100usize;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--iterations" => {
                let value = args
                    .next()
                    .ok_or_else(|| "--iterations needs a number".to_string())?;
                iterations = value.parse().map_err(|err| format!("{err}"))?;
            }
            other => return Err(format!("unknown argument `{other}`").into()),
        }
    }
    if iterations == 0 {
        return Err("iterations must be > 0".into());
    }
    let warmup = 10usize.min(iterations);
    let source = std::fs::read_to_string(&script_path)
        .map_err(|err| format!("cannot read {script_path}: {err}"))?;

    // Verify one full run succeeds before timing anything.
    let _ = evaluate(&source)?;

    // parse only
    for _ in 0..warmup {
        let _ = parse(&source).map_err(|err| format!("parse: {err:?}"))?;
    }
    let mut parse_us = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let _ = parse(&source).map_err(|err| format!("parse: {err:?}"))?;
        parse_us.push(started.elapsed().as_secs_f64() * 1_000_000.0);
    }

    // parse + evaluate (parse is inside the timed region, like one `codex run` does)
    for _ in 0..warmup {
        let _ = evaluate(&source)?;
    }
    let mut eval_us = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let started = Instant::now();
        let _ = evaluate(&source)?;
        eval_us.push(started.elapsed().as_secs_f64() * 1_000_000.0);
    }

    // simple loop step rate under the default budget
    let step_source = "let n = 0\nwhile n < 100000 {\n  n = n + 1\n}\nn";
    let step_program = parse(step_source).map_err(|err| format!("parse: {err:?}"))?;
    let mut ctx = fresh_ctx(step_source)?;
    let started = Instant::now();
    let outcome = evaluate_program(&step_program, &mut ctx);
    let elapsed = started.elapsed().as_secs_f64();
    if let Some(err) = outcome.error {
        return Err(format!("step-rate loop failed: {}", err.message).into());
    }
    let steps = ctx.meter().steps();
    let steps_per_sec = if elapsed > 0.0 {
        steps as f64 / elapsed
    } else {
        0.0
    };

    let report = serde_json::json!({
        "script": script_path,
        "iterations": iterations,
        "warmup": warmup,
        "parse_us": stats(parse_us),
        "parse_eval_us": stats(eval_us),
        "step_rate": {
            "steps": steps,
            "elapsed_ms": ((elapsed * 1000.0 * 100.0).round() / 100.0),
            "steps_per_sec": (steps_per_sec.round()),
        },
    });
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}
