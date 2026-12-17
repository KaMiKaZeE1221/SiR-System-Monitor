use std::{
    collections::BTreeMap,
    fs::File,
    io::Write,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::sensor_host::SensorHostManager;
use zip::{ZipWriter, write::SimpleFileOptions};

pub fn list() -> Value {
    json!([
        { "id": "system-report", "label": "System & App Report", "description": "Collect Rust runtime, Windows, permission, process, and application information.", "icon": "bi-info-circle", "kind": "system" },
        { "id": "sensor-check", "label": "Quick Sensor Check", "description": "Verify the built-in collector and summarize its sensor groups and response time.", "icon": "bi-speedometer2", "kind": "system" },
        { "id": "enhanced-sensor-check", "label": "Enhanced Hardware Check", "description": "Exercise enhanced discovery and summarize processor, graphics, board, and peripheral availability.", "icon": "bi-cpu", "kind": "system" },
        { "id": "startup-timing", "label": "Sensor Startup Timing", "description": "Restart the collector and measure standard and enhanced startup responses.", "icon": "bi-stopwatch", "kind": "system" },
        { "id": "collector-recovery", "label": "Collector Recovery Check", "description": "Restart the compatibility collector and confirm telemetry recovers.", "icon": "bi-arrow-repeat", "kind": "system" },
        { "id": "performance-benchmark", "label": "Sensor Performance Benchmark", "description": "Measure five sequential sensor snapshots and report latency statistics.", "icon": "bi-activity", "kind": "system" }
    ])
}

pub fn run(id: &str, host: &mut SensorHostManager) -> Result<Value, String> {
    let (label, output) = match id {
        "system-report" => ("System & App Report", system_report()),
        "sensor-check" => (
            "Quick Sensor Check",
            single_snapshot_report(host, false, "Built-in sensor snapshot")?,
        ),
        "enhanced-sensor-check" => (
            "Enhanced Hardware Check",
            single_snapshot_report(host, true, "Enhanced hardware snapshot")?,
        ),
        "startup-timing" => ("Sensor Startup Timing", startup_timing(host)?),
        "collector-recovery" => ("Collector Recovery Check", collector_recovery(host)?),
        "performance-benchmark" => ("Sensor Performance Benchmark", benchmark(host)?),
        _ => return Err("Unknown diagnostic selection.".to_string()),
    };
    Ok(json!({
        "ok": true,
        "immediate": true,
        "id": id,
        "label": label,
        "output": output
    }))
}

pub fn create_support_bundle(
    host: &mut SensorHostManager,
    renderer_payload: &Value,
    output_directory: &Path,
) -> Result<Value, String> {
    std::fs::create_dir_all(output_directory).map_err(|error| error.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    let output_path = output_directory.join(format!(
        "{}-{stamp}.zip",
        crate::branding::SUPPORT_BUNDLE_PREFIX
    ));
    let file = File::create(&output_path).map_err(|error| error.to_string())?;
    let mut archive = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let mut combined = String::new();
    for id in [
        "system-report",
        "sensor-check",
        "enhanced-sensor-check",
        "startup-timing",
        "collector-recovery",
        "performance-benchmark",
    ] {
        let result = run(id, host)?;
        let label = result.get("label").and_then(Value::as_str).unwrap_or(id);
        let output = result.get("output").and_then(Value::as_str).unwrap_or("");
        combined.push_str(&format!(
            "================================================================\n{label}\n================================================================\n{output}\n\n"
        ));
    }

    let manifest = json!({
        "formatVersion": 2,
        "app": crate::branding::APP_NAME,
        "version": env!("CARGO_PKG_VERSION"),
        "generatedUnixSeconds": stamp,
        "diagnosticsIncluded": 6,
        "privacy": "Renderer fields with sensitive key names and all custom sensor names were removed. Review files before sharing."
    });
    write_zip_file(
        &mut archive,
        "manifest.json",
        &serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?,
        options,
    )?;
    write_zip_file(&mut archive, "diagnostics.txt", &combined, options)?;
    let scrubbed = scrub_support_value(renderer_payload, "");
    write_zip_file(
        &mut archive,
        "renderer-support-data.json",
        &serde_json::to_string_pretty(&scrubbed).map_err(|error| error.to_string())?,
        options,
    )?;
    archive.finish().map_err(|error| error.to_string())?;
    let bytes = std::fs::metadata(&output_path)
        .map_err(|error| error.to_string())?
        .len();
    Ok(json!({
        "ok": true,
        "filePath": output_path.display().to_string(),
        "bytes": bytes
    }))
}

fn write_zip_file(
    archive: &mut ZipWriter<File>,
    name: &str,
    contents: &str,
    options: SimpleFileOptions,
) -> Result<(), String> {
    archive
        .start_file(name, options)
        .map_err(|error| error.to_string())?;
    archive
        .write_all(contents.as_bytes())
        .map_err(|error| error.to_string())
}

fn scrub_support_value(value: &Value, key: &str) -> Value {
    let key_lower = key.to_ascii_lowercase();
    if ["token", "password", "credential", "secret", "authtoken"]
        .iter()
        .any(|needle| key_lower.contains(needle))
    {
        return Value::String("[redacted]".to_string());
    }
    if key_lower == "name" {
        return Value::String("[sensor name redacted]".to_string());
    }
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .map(|(child_key, child)| {
                    (child_key.clone(), scrub_support_value(child, child_key))
                })
                .collect(),
        ),
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|child| scrub_support_value(child, key))
                .collect(),
        ),
        _ => value.clone(),
    }
}

fn system_report() -> String {
    let executable = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "Unavailable".to_string());
    let processors = std::thread::available_parallelism().map_or(0, |count| count.get());
    [
        "SiR System Monitor - Rust System & App Diagnostic Report".to_string(),
        format!("Generated: {:?}", std::time::SystemTime::now()),
        String::new(),
        "[Application]".to_string(),
        format!(
            "{} version: {}",
            crate::branding::APP_NAME,
            env!("CARGO_PKG_VERSION")
        ),
        format!("Process ID: {}", std::process::id()),
        format!("Executable: {executable}"),
        format!("Desktop backend: {}", crate::branding::BACKEND),
        "Sensor backend: SiR compatibility sensor host".to_string(),
        String::new(),
        "[Runtime]".to_string(),
        format!("Operating system: {}", std::env::consts::OS),
        format!("Architecture: {}", std::env::consts::ARCH),
        format!("Logical processors: {processors}"),
        "Fan-control commands remain guarded by the sensor host lease and BIOS fallback."
            .to_string(),
    ]
    .join("\n")
}

fn single_snapshot_report(
    host: &mut SensorHostManager,
    enhanced: bool,
    heading: &str,
) -> Result<String, String> {
    let started = Instant::now();
    let snapshot = host
        .snapshot(enhanced, None)
        .map_err(|error| error.to_string())?;
    Ok(format_snapshot(
        heading,
        started.elapsed().as_millis(),
        &snapshot,
    ))
}

fn startup_timing(host: &mut SensorHostManager) -> Result<String, String> {
    host.shutdown();
    let standard_started = Instant::now();
    let standard = host
        .snapshot(false, None)
        .map_err(|error| error.to_string())?;
    let standard_ms = standard_started.elapsed().as_millis();
    host.shutdown();
    let enhanced_started = Instant::now();
    let enhanced = host
        .snapshot(true, None)
        .map_err(|error| error.to_string())?;
    let enhanced_ms = enhanced_started.elapsed().as_millis();
    Ok(format!(
        "{}\n\n{}",
        format_snapshot("Cold built-in startup", standard_ms, &standard),
        format_snapshot("Cold enhanced startup", enhanced_ms, &enhanced)
    ))
}

fn collector_recovery(host: &mut SensorHostManager) -> Result<String, String> {
    let before = host
        .snapshot(false, None)
        .map_err(|error| error.to_string())?;
    let before_count = sensor_count(&before);
    host.shutdown();
    let started = Instant::now();
    let after = host
        .snapshot(false, None)
        .map_err(|error| error.to_string())?;
    let after_count = sensor_count(&after);
    Ok(format!(
        "Collector stopped cleanly and restarted in {} ms.\nSensors before restart: {before_count}\nSensors after restart: {after_count}\nRecovery: {}",
        started.elapsed().as_millis(),
        if after_count > 0 { "PASS" } else { "FAIL" }
    ))
}

fn benchmark(host: &mut SensorHostManager) -> Result<String, String> {
    let mut samples = Vec::with_capacity(5);
    let mut last_count = 0;
    for _ in 0..5 {
        let started = Instant::now();
        let snapshot = host
            .snapshot(false, None)
            .map_err(|error| error.to_string())?;
        samples.push(started.elapsed().as_secs_f64() * 1_000.0);
        last_count = sensor_count(&snapshot);
    }
    let minimum = samples.iter().copied().fold(f64::INFINITY, f64::min);
    let maximum = samples.iter().copied().fold(0.0, f64::max);
    let average = samples.iter().sum::<f64>() / samples.len() as f64;
    Ok(format!(
        "Snapshots: {}\nDetected sensors: {last_count}\nMinimum: {minimum:.2} ms\nAverage: {average:.2} ms\nMaximum: {maximum:.2} ms\nSamples: {}",
        samples.len(),
        samples
            .iter()
            .map(|sample| format!("{sample:.2} ms"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn format_snapshot(heading: &str, elapsed_ms: u128, snapshot: &Value) -> String {
    let sensors = snapshot
        .get("sensors")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut groups = BTreeMap::<String, usize>::new();
    for sensor in &sensors {
        let group = sensor
            .get("group")
            .and_then(Value::as_str)
            .unwrap_or("other")
            .to_string();
        *groups.entry(group).or_default() += 1;
    }
    let diagnostics = snapshot.get("diagnostics").cloned().unwrap_or(Value::Null);
    format!(
        "{heading}\nElapsed: {elapsed_ms} ms\nSensors: {}\nGroups: {}\nDiagnostics:\n{}",
        sensors.len(),
        groups
            .iter()
            .map(|(group, count)| format!("{group}={count}"))
            .collect::<Vec<_>>()
            .join(", "),
        serde_json::to_string_pretty(&diagnostics).unwrap_or_else(|_| "Unavailable".to_string())
    )
}

fn sensor_count(snapshot: &Value) -> usize {
    snapshot
        .get("sensors")
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}
