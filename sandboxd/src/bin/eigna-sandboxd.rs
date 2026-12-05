//! `eigna-sandboxd` Linux host control daemon and offline configuration validator.
//!
//! Usage:
//!   eigna-sandboxd --config /etc/eigna-sandboxd/config.json --check
//!   eigna-sandboxd --config /etc/eigna-sandboxd/config.json
//!
//! ponytail: stdlib `TcpListener` keeps binary zero-dependency and tiny; swap to async
//! epoll/tokio when a single host exceeds ~500 concurrent microVM control connections.

use eigna_sandboxd::{
    FirecrackerDriver, ProvisionBotRequest, QuotaState, SandboxHostConfig, SandboxOrchestrator,
    SandboxProvider, ZfsCowDriver,
};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

struct CliArgs {
    config_path: Option<PathBuf>,
    check_only: bool,
    print_default_config: bool,
}

fn parse_args(args: &[String]) -> Result<CliArgs, String> {
    let mut parsed = CliArgs {
        config_path: None,
        check_only: false,
        print_default_config: false,
    };
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--config" | "-c" => {
                i += 1;
                let path = args
                    .get(i)
                    .ok_or_else(|| "Missing path after --config.".to_string())?;
                parsed.config_path = Some(PathBuf::from(path));
            }
            "--check" => parsed.check_only = true,
            "--print-default-config" => parsed.print_default_config = true,
            "--help" | "-h" => {
                return Err(
                    "Usage: eigna-sandboxd [--config <path>] [--check] [--print-default-config]"
                        .into(),
                );
            }
            other => return Err(format!("Unknown argument: {other}")),
        }
        i += 1;
    }
    Ok(parsed)
}

fn load_host_config(path: Option<&PathBuf>) -> Result<SandboxHostConfig, String> {
    let cfg = match path {
        Some(p) => {
            let raw = fs::read_to_string(p)
                .map_err(|e| format!("Failed reading config {}: {e}", p.display()))?;
            serde_json::from_str::<SandboxHostConfig>(&raw)
                .map_err(|e| format!("Invalid config JSON in {}: {e}", p.display()))?
        }
        None => SandboxHostConfig::default(),
    };
    cfg.validate()?;
    Ok(cfg)
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn write_http_json(stream: &mut TcpStream, status: &str, body: &Value) {
    let payload = serde_json::to_string(body).unwrap_or_else(|_| "{}".into());
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        payload.len(),
        payload
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn handle_control_request(
    orch: &mut SandboxOrchestrator<ZfsCowDriver, FirecrackerDriver>,
    method: &str,
    path: &str,
    body: &str,
) -> (&'static str, Value) {
    let now = now_epoch_secs();
    match (method, path) {
        ("GET", "/health") => (
            "200 OK",
            json!({
                "ok": true,
                "service": "eigna-sandboxd",
                "pool": orch.host_config.pool_name,
                "baseSnapshot": orch.host_config.base_snapshot,
                "bots": orch.all_bots().len(),
            }),
        ),
        ("GET", "/v1/quota") => (
            "200 OK",
            serde_json::to_value(orch.quota_snapshot()).unwrap_or(Value::Null),
        ),
        ("POST", "/v1/bots/provision") => match serde_json::from_str::<ProvisionBotRequest>(body) {
            Ok(req) => match orch.provision_bot(req, now) {
                Ok(rec) => (
                    "201 Created",
                    serde_json::to_value(rec).unwrap_or(Value::Null),
                ),
                Err(err) => ("403 Forbidden", json!({ "error": err.to_string() })),
            },
            Err(err) => ("400 Bad Request", json!({ "error": err.to_string() })),
        },
        ("POST", "/v1/bots/sweep-idle") => match orch.sweep_idle(now) {
            Ok(events) => ("200 OK", json!({ "paused": events })),
            Err(err) => (
                "500 Internal Server Error",
                json!({ "error": err.to_string() }),
            ),
        },
        _ => (
            "404 Not Found",
            json!({ "error": "Unknown control route." }),
        ),
    }
}

fn serve_connection(
    mut stream: TcpStream,
    orch: &mut SandboxOrchestrator<ZfsCowDriver, FirecrackerDriver>,
) {
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() || request_line.trim().is_empty() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut content_len: usize = 0;
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if line == "\r\n" || line == "\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        content_len = v.trim().parse().unwrap_or(0).min(1024 * 1024);
                    }
                }
            }
        }
    }

    let mut body_buf = vec![0u8; content_len];
    if content_len > 0 && reader.read_exact(&mut body_buf).is_err() {
        write_http_json(
            &mut stream,
            "400 Bad Request",
            &json!({ "error": "Truncated request body." }),
        );
        return;
    }
    let body = String::from_utf8_lossy(&body_buf);
    let (status, payload) = handle_control_request(orch, method, path, &body);
    write_http_json(&mut stream, status, &payload);
}

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().collect();
    let cli = match parse_args(&argv) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };

    if cli.print_default_config {
        let json = serde_json::to_string_pretty(&SandboxHostConfig::default())
            .expect("serialize default config");
        println!("{json}");
        return ExitCode::SUCCESS;
    }

    let cfg = match load_host_config(cli.config_path.as_ref()) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("config check failed: {err}");
            return ExitCode::FAILURE;
        }
    };

    if cli.check_only {
        let summary = json!({
            "ok": true,
            "mode": "check",
            "poolName": cfg.pool_name,
            "baseSnapshot": cfg.base_snapshot,
            "bindAddr": cfg.bind_addr,
            "relayUrl": cfg.relay_url,
            "defaultVcpuCount": cfg.default_vcpu_count,
            "defaultMemSizeMib": cfg.default_mem_size_mib,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&summary).unwrap_or_default()
        );
        return ExitCode::SUCCESS;
    }

    let disk = match ZfsCowDriver::new(
        cfg.pool_name.clone(),
        cfg.base_snapshot.clone(),
        cfg.vols_root.clone(),
        cfg.key_root.clone(),
    ) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("failed initializing ZFS driver: {err}");
            return ExitCode::FAILURE;
        }
    };
    let vm = FirecrackerDriver::default();
    let bind_addr = cfg.bind_addr.clone();
    let mut orch = match SandboxOrchestrator::new(cfg, disk, vm, QuotaState::default()) {
        Ok(o) => o,
        Err(err) => {
            eprintln!("failed initializing sandbox orchestrator: {err}");
            return ExitCode::FAILURE;
        }
    };

    let listener = match TcpListener::bind(&bind_addr) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("failed binding control server on {bind_addr}: {err}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!("eigna-sandboxd listening on {bind_addr}");

    for stream in listener.incoming().flatten() {
        serve_connection(stream, &mut orch);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use eigna_sandboxd::SandboxRuntimeMode;

    #[test]
    fn parses_check_and_config_flags_and_validates_default_host_config() {
        let args = vec![
            "eigna-sandboxd".into(),
            "--config".into(),
            "/etc/eigna-sandboxd/config.json".into(),
            "--check".into(),
        ];
        let parsed = parse_args(&args).unwrap();
        assert!(parsed.check_only);
        assert_eq!(
            parsed.config_path.unwrap().to_str().unwrap(),
            "/etc/eigna-sandboxd/config.json"
        );

        let cfg = SandboxHostConfig::default();
        assert!(cfg.validate().is_ok());

        let mut bad_cfg = cfg.clone();
        bad_cfg.pool_name = "bad;pool".into();
        assert!(bad_cfg.validate().is_err());

        let mut bad_relay = cfg;
        bad_relay.relay_url = "http://plain.example".into();
        assert!(bad_relay.validate().is_err());
    }

    #[test]
    fn control_router_serves_health_quota_and_rejects_free_cloud_provision() {
        let cfg = SandboxHostConfig::default();
        let disk = ZfsCowDriver::default();
        let vm = FirecrackerDriver { dry_run: true };
        let mut orch = SandboxOrchestrator::new(cfg, disk, vm, QuotaState::default()).unwrap();

        let (st, health) = handle_control_request(&mut orch, "GET", "/health", "");
        assert_eq!(st, "200 OK");
        assert_eq!(health["ok"], true);
        assert_eq!(health["service"], "eigna-sandboxd");

        let (q_st, quota) = handle_control_request(&mut orch, "GET", "/v1/quota", "");
        assert_eq!(q_st, "200 OK");
        assert_eq!(quota["plan"], "free_local");

        let req = ProvisionBotRequest {
            org_id: "acme".into(),
            bot_id: "cw-coder".into(),
            mode: SandboxRuntimeMode::EignaCloud,
            pq_key_fingerprint: "pqfp_1".into(),
            always_on: false,
            local_workspace_root: None,
        };
        let body = serde_json::to_string(&req).unwrap();
        let (p_st, p_body) = handle_control_request(&mut orch, "POST", "/v1/bots/provision", &body);
        assert_eq!(p_st, "403 Forbidden");
        assert!(p_body["error"].as_str().unwrap().contains("Pro Cloud"));
    }
}
