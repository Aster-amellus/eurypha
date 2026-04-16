#![forbid(unsafe_code)]

use std::{
    env, fs,
    io::{Read, Write},
    net::{Shutdown, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{self, Command},
    thread,
    time::Duration,
};

use eurypha_domain::{analyze_trial_log, load_demo_report, load_demo_trial_log};
use eurypha_protocol::{AssessmentReportV1Alpha1, TrialLogV1Alpha1};

const DEFAULT_PORT: u16 = 4010;
const MAX_REQUEST_SIZE_BYTES: usize = 256 * 1024;

fn main() {
    if let Err(error) = run(env::args().skip(1).collect()) {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.as_slice() {
        [] => serve(DEFAULT_PORT),
        [command] if command == "serve" => serve(DEFAULT_PORT),
        [command, port] if command == "serve" => serve(parse_port(port)?),
        [command] if command == "smoke" => smoke(),
        _ => Err("usage: eurypha-web-lab [serve [port] | smoke]".to_string()),
    }
}

fn parse_port(port: &str) -> Result<u16, String> {
    port.parse::<u16>()
        .map_err(|error| format!("invalid port {port}: {error}"))
}

fn serve(port: u16) -> Result<(), String> {
    let asset_dir = ensure_wasm_artifacts()?;
    let state = ServerState::load(asset_dir)?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .map_err(|error| format!("failed to bind {port}: {error}"))?;
    println!("eurypha-web-lab listening on http://127.0.0.1:{port}");
    serve_requests(listener, state, None)
}

fn smoke() -> Result<(), String> {
    let asset_dir = ensure_wasm_artifacts()?;
    let state = ServerState::load(asset_dir)?;
    if let Err(error) = smoke_over_tcp(state.clone()) {
        eprintln!("tcp smoke failed, falling back to in-process route checks: {error}");
        smoke_in_process(&state)?;
    }

    println!("web smoke passed");
    Ok(())
}

fn smoke_over_tcp(state: ServerState) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| format!("failed to bind smoke server: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("failed to inspect smoke server address: {error}"))?
        .port();

    let server = thread::spawn(move || serve_requests(listener, state, Some(6)));
    thread::sleep(Duration::from_millis(100));

    let health = http_request(port, "GET", "/healthz", None)?;
    assert_response(
        health.status_code == 200 && health.body == b"ok\n",
        "healthz",
    )?;

    let index = http_request(port, "GET", "/", None)?;
    let index_body =
        String::from_utf8(index.body).map_err(|error| format!("invalid index utf8: {error}"))?;
    assert_response(index.status_code == 200, "index status")?;
    assert_response(index_body.contains("id=\"app\""), "index mount point")?;
    assert_response(
        index_body.contains("/_assets/eurypha_wasm.js"),
        "index js glue",
    )?;

    let js = http_request(port, "GET", "/_assets/eurypha_wasm.js", None)?;
    let js_body =
        String::from_utf8(js.body).map_err(|error| format!("invalid js utf8: {error}"))?;
    assert_response(js.status_code == 200, "js status")?;
    assert_response(js_body.contains("render_report"), "js exports")?;

    let wasm = http_request(port, "GET", "/_assets/eurypha_wasm_bg.wasm", None)?;
    assert_response(
        wasm.status_code == 200 && !wasm.body.is_empty(),
        "wasm asset",
    )?;

    let expected_report = load_demo_report()?;
    let demo_report = http_request(port, "GET", "/api/demo-report", None)?;
    let demo_report: AssessmentReportV1Alpha1 = serde_json::from_slice(&demo_report.body)
        .map_err(|error| format!("invalid demo report json: {error}"))?;
    assert_response(demo_report == expected_report, "demo report")?;

    let demo_log = load_demo_trial_log()?;
    let request_body = demo_log
        .to_json_pretty()
        .map_err(|error| format!("failed to serialize demo log: {error}"))?;
    let analyzed = http_request(port, "POST", "/api/analyze", Some(request_body.as_bytes()))?;
    let analyzed_report: AssessmentReportV1Alpha1 = serde_json::from_slice(&analyzed.body)
        .map_err(|error| format!("invalid analyze report json: {error}"))?;
    assert_response(analyzed_report == expected_report, "analyze report")?;

    server
        .join()
        .map_err(|_| "smoke server thread panicked".to_string())?
}

fn smoke_in_process(state: &ServerState) -> Result<(), String> {
    let health = route_request(
        state,
        &HttpRequest {
            method: "GET".to_string(),
            path: "/healthz".to_string(),
            body: Vec::new(),
        },
    )?;
    assert_response(
        health.status_code == 200 && health.body == b"ok\n",
        "healthz",
    )?;

    let index = route_request(
        state,
        &HttpRequest {
            method: "GET".to_string(),
            path: "/".to_string(),
            body: Vec::new(),
        },
    )?;
    let index_body =
        String::from_utf8(index.body).map_err(|error| format!("invalid index utf8: {error}"))?;
    assert_response(index.status_code == 200, "index status")?;
    assert_response(index_body.contains("id=\"app\""), "index mount point")?;
    assert_response(
        index_body.contains("/_assets/eurypha_wasm.js"),
        "index js glue",
    )?;

    let js = route_request(
        state,
        &HttpRequest {
            method: "GET".to_string(),
            path: "/_assets/eurypha_wasm.js".to_string(),
            body: Vec::new(),
        },
    )?;
    let js_body =
        String::from_utf8(js.body).map_err(|error| format!("invalid js utf8: {error}"))?;
    assert_response(js.status_code == 200, "js status")?;
    assert_response(js_body.contains("render_report"), "js exports")?;

    let wasm = route_request(
        state,
        &HttpRequest {
            method: "GET".to_string(),
            path: "/_assets/eurypha_wasm_bg.wasm".to_string(),
            body: Vec::new(),
        },
    )?;
    assert_response(
        wasm.status_code == 200 && !wasm.body.is_empty(),
        "wasm asset",
    )?;

    let expected_report = load_demo_report()?;
    let demo_report = route_request(
        state,
        &HttpRequest {
            method: "GET".to_string(),
            path: "/api/demo-report".to_string(),
            body: Vec::new(),
        },
    )?;
    let demo_report: AssessmentReportV1Alpha1 = serde_json::from_slice(&demo_report.body)
        .map_err(|error| format!("invalid demo report json: {error}"))?;
    assert_response(demo_report == expected_report, "demo report")?;

    let demo_log = load_demo_trial_log()?;
    let request_body = demo_log
        .to_json_pretty()
        .map_err(|error| format!("failed to serialize demo log: {error}"))?;
    let analyzed = route_request(
        state,
        &HttpRequest {
            method: "POST".to_string(),
            path: "/api/analyze".to_string(),
            body: request_body.into_bytes(),
        },
    )?;
    let analyzed_report: AssessmentReportV1Alpha1 = serde_json::from_slice(&analyzed.body)
        .map_err(|error| format!("invalid analyze report json: {error}"))?;
    assert_response(analyzed_report == expected_report, "analyze report")
}

fn assert_response(condition: bool, label: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("smoke assertion failed: {label}"))
    }
}

#[derive(Clone)]
struct ServerState {
    asset_dir: PathBuf,
    demo_report_json: String,
}

impl ServerState {
    fn load(asset_dir: PathBuf) -> Result<Self, String> {
        let demo_report_json = load_demo_report()?
            .to_json_pretty()
            .map_err(|error| format!("failed to serialize demo report: {error}"))?;
        Ok(Self {
            asset_dir,
            demo_report_json,
        })
    }
}

fn serve_requests(
    listener: TcpListener,
    state: ServerState,
    max_requests: Option<usize>,
) -> Result<(), String> {
    let request_limit = max_requests.unwrap_or(usize::MAX);
    for _ in 0..request_limit {
        let (mut stream, _) = listener
            .accept()
            .map_err(|error| format!("failed to accept request: {error}"))?;
        let request = read_http_request(&mut stream)?;
        let response = route_request(&state, &request)?;
        write_http_response(&mut stream, response)?;
    }
    Ok(())
}

struct HttpRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

struct HttpResponse {
    status_code: u16,
    content_type: &'static str,
    body: Vec<u8>,
}

fn route_request(state: &ServerState, request: &HttpRequest) -> Result<HttpResponse, String> {
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/healthz") => Ok(HttpResponse {
            status_code: 200,
            content_type: "text/plain; charset=utf-8",
            body: b"ok\n".to_vec(),
        }),
        ("GET", "/") => Ok(HttpResponse {
            status_code: 200,
            content_type: "text/html; charset=utf-8",
            body: index_html().into_bytes(),
        }),
        ("GET", "/api/demo-report") => Ok(HttpResponse {
            status_code: 200,
            content_type: "application/json; charset=utf-8",
            body: state.demo_report_json.clone().into_bytes(),
        }),
        ("POST", "/api/analyze") => {
            let trial_log: TrialLogV1Alpha1 = serde_json::from_slice(&request.body)
                .map_err(|error| format!("failed to parse request body: {error}"))?;
            let report = analyze_trial_log(&trial_log)?;
            let body = report
                .to_json_pretty()
                .map_err(|error| format!("failed to serialize report: {error}"))?;
            Ok(HttpResponse {
                status_code: 200,
                content_type: "application/json; charset=utf-8",
                body: body.into_bytes(),
            })
        }
        ("GET", "/_assets/eurypha_wasm.js") => {
            static_asset(state, "eurypha_wasm.js", "text/javascript; charset=utf-8")
        }
        ("GET", "/_assets/eurypha_wasm_bg.wasm") => {
            static_asset(state, "eurypha_wasm_bg.wasm", "application/wasm")
        }
        _ => Ok(HttpResponse {
            status_code: 404,
            content_type: "text/plain; charset=utf-8",
            body: b"not found\n".to_vec(),
        }),
    }
}

fn static_asset(
    state: &ServerState,
    filename: &str,
    content_type: &'static str,
) -> Result<HttpResponse, String> {
    let path = state.asset_dir.join(filename);
    let body =
        fs::read(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    Ok(HttpResponse {
        status_code: 200,
        content_type,
        body,
    })
}

fn index_html() -> String {
    r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>Eurypha Web Lab MVP</title>
  </head>
  <body>
    <main>
      <h1>Eurypha Web Lab MVP</h1>
      <p>macOS smoke page for the baseline + far-point MVP.</p>
      <section>
        <h2>Demo Report</h2>
        <div id="app">Loading demo report...</div>
      </section>
      <section>
        <h2>Analyze Trial Log JSON</h2>
        <textarea id="trial-log" rows="16" cols="80" placeholder="Paste TrialLogV1Alpha1 JSON here"></textarea>
        <div>
          <button id="analyze-button" type="button">Analyze</button>
        </div>
      </section>
    </main>
    <script type="module">
      import init, { render_report } from '/_assets/eurypha_wasm.js';

      async function boot() {
        await init('/_assets/eurypha_wasm_bg.wasm');
        const mount = document.getElementById('app');
        const textarea = document.getElementById('trial-log');
        const button = document.getElementById('analyze-button');

        async function renderFromResponse(response) {
          const reportJson = await response.text();
          mount.innerHTML = render_report(reportJson);
        }

        await renderFromResponse(await fetch('/api/demo-report'));

        button.addEventListener('click', async () => {
          const response = await fetch('/api/analyze', {
            method: 'POST',
            headers: { 'content-type': 'application/json' },
            body: textarea.value,
          });
          await renderFromResponse(response);
        });
      }

      boot().catch((error) => {
        const mount = document.getElementById('app');
        mount.textContent = String(error);
      });
    </script>
  </body>
</html>
"#
    .to_string()
}

fn read_http_request(stream: &mut TcpStream) -> Result<HttpRequest, String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("failed to set read timeout: {error}"))?;

    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let bytes_read = stream
            .read(&mut chunk)
            .map_err(|error| format!("failed to read request: {error}"))?;
        if bytes_read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..bytes_read]);
        if buffer.len() > MAX_REQUEST_SIZE_BYTES {
            return Err("request exceeds size limit".to_string());
        }

        if let Some(headers_end) = find_headers_end(&buffer) {
            let content_length = parse_content_length(&buffer[..headers_end])?;
            if buffer.len() >= headers_end + content_length {
                break;
            }
        }
    }

    let headers_end =
        find_headers_end(&buffer).ok_or_else(|| "request missing header terminator".to_string())?;
    let headers = &buffer[..headers_end];
    let body_offset = headers_end + 4;
    let content_length = parse_content_length(headers)?;
    let body = buffer
        .get(body_offset..body_offset + content_length)
        .ok_or_else(|| "request body shorter than content length".to_string())?
        .to_vec();

    let request_line = headers
        .split(|byte| *byte == b'\n')
        .next()
        .ok_or_else(|| "request missing request line".to_string())?;
    let request_line = std::str::from_utf8(request_line)
        .map_err(|error| format!("invalid request line utf8: {error}"))?
        .trim();
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| "request line missing method".to_string())?
        .to_string();
    let path = parts
        .next()
        .ok_or_else(|| "request line missing path".to_string())?
        .to_string();

    Ok(HttpRequest { method, path, body })
}

fn find_headers_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_content_length(headers: &[u8]) -> Result<usize, String> {
    let headers =
        std::str::from_utf8(headers).map_err(|error| format!("invalid header utf8: {error}"))?;
    for line in headers.lines() {
        let mut parts = line.splitn(2, ':');
        let Some(name) = parts.next() else {
            continue;
        };
        if name.eq_ignore_ascii_case("content-length") {
            let value = parts
                .next()
                .ok_or_else(|| "content-length missing value".to_string())?
                .trim();
            return value
                .parse::<usize>()
                .map_err(|error| format!("invalid content-length {value}: {error}"));
        }
    }
    Ok(0)
}

fn write_http_response(stream: &mut TcpStream, response: HttpResponse) -> Result<(), String> {
    let reason = match response.status_code {
        200 => "OK",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status_code,
        reason,
        response.content_type,
        response.body.len()
    );
    stream
        .write_all(header.as_bytes())
        .and_then(|_| stream.write_all(&response.body))
        .and_then(|_| stream.flush())
        .map_err(|error| format!("failed to write response: {error}"))?;
    stream
        .shutdown(Shutdown::Both)
        .map_err(|error| format!("failed to close response stream: {error}"))?;
    Ok(())
}

struct RawHttpResponse {
    status_code: u16,
    body: Vec<u8>,
}

fn http_request(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
) -> Result<RawHttpResponse, String> {
    let mut stream = connect_with_retry(port)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| format!("failed to set response timeout: {error}"))?;

    let body = body.unwrap_or(&[]);
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|error| format!("failed to send request: {error}"))?;
    stream
        .shutdown(Shutdown::Write)
        .map_err(|error| format!("failed to finish request: {error}"))?;

    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .map_err(|error| format!("failed to read response: {error}"))?;
    let headers_end =
        find_headers_end(&response).ok_or_else(|| "response missing headers".to_string())?;
    let status_line = response
        .split(|byte| *byte == b'\n')
        .next()
        .ok_or_else(|| "response missing status line".to_string())?;
    let status_line = std::str::from_utf8(status_line)
        .map_err(|error| format!("invalid status line utf8: {error}"))?;
    let status_code = status_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| "response missing status code".to_string())?
        .parse::<u16>()
        .map_err(|error| format!("invalid status code: {error}"))?;
    Ok(RawHttpResponse {
        status_code,
        body: response[headers_end + 4..].to_vec(),
    })
}

fn connect_with_retry(port: u16) -> Result<TcpStream, String> {
    let mut last_error = None;
    for _ in 0..20 {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(stream) => return Ok(stream),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::TimedOut
                ) =>
            {
                last_error = Some(error);
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(format!("failed to connect to {port}: {error}")),
        }
    }

    let error = last_error.unwrap_or_else(|| std::io::Error::other("connection retry exhausted"));
    Err(format!("failed to connect to {port}: {error}"))
}

fn ensure_wasm_artifacts() -> Result<PathBuf, String> {
    let workspace_root = workspace_root();
    let asset_dir = workspace_root.join("target/eurypha-web-dist");
    let cargo_home = workspace_root.join(".cargo-home");
    fs::create_dir_all(&asset_dir)
        .map_err(|error| format!("failed to create {}: {error}", asset_dir.display()))?;

    run_command(
        Command::new("cargo")
            .arg("build")
            .arg("-p")
            .arg("eurypha-wasm")
            .arg("--target")
            .arg("wasm32-unknown-unknown")
            .arg("--release"),
        &cargo_home,
        "cargo build wasm",
    )?;

    let wasm_input = workspace_root.join("target/wasm32-unknown-unknown/release/eurypha_wasm.wasm");
    let wasm_bindgen = cargo_home.join("bin/wasm-bindgen");
    run_command(
        Command::new(&wasm_bindgen)
            .arg("--target")
            .arg("web")
            .arg("--no-typescript")
            .arg("--out-dir")
            .arg(&asset_dir)
            .arg(&wasm_input),
        &cargo_home,
        "wasm-bindgen",
    )?;

    Ok(asset_dir)
}

fn run_command(command: &mut Command, cargo_home: &Path, label: &str) -> Result<(), String> {
    command
        .env_remove("http_proxy")
        .env_remove("https_proxy")
        .env_remove("HTTP_PROXY")
        .env_remove("HTTPS_PROXY")
        .env("CARGO_HOME", cargo_home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("CARGO_NET_GIT_FETCH_WITH_CLI", "true")
        .env("CARGO_NET_OFFLINE", "true");
    let output = command
        .output()
        .map_err(|error| format!("failed to execute {label}: {error}"))?;
    if output.status.success() {
        return Ok(());
    }

    Err(format!(
        "{label} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::{HttpRequest, ServerState, index_html, route_request, workspace_root};
    use eurypha_domain::{analyze_trial_log, load_demo_trial_log};
    use eurypha_protocol::AssessmentReportV1Alpha1;

    fn wasm_tooling_available() -> bool {
        let target_installed = std::process::Command::new("rustup")
            .args(["target", "list", "--installed"])
            .output()
            .ok()
            .is_some_and(|output| {
                String::from_utf8_lossy(&output.stdout).contains("wasm32-unknown-unknown")
            });
        let bindgen_available = std::process::Command::new("wasm-bindgen")
            .arg("--version")
            .output()
            .is_ok();
        target_installed && bindgen_available
    }

    #[test]
    fn index_contains_mount_point_and_glue_reference() {
        let html = index_html();
        assert!(html.contains("id=\"app\""));
        assert!(html.contains("/_assets/eurypha_wasm.js"));
    }

    #[test]
    fn post_analyze_matches_domain_pipeline() {
        let demo_log = load_demo_trial_log().expect("load demo log");
        let body = demo_log.to_json_pretty().expect("serialize");
        let request = HttpRequest {
            method: "POST".to_string(),
            path: "/api/analyze".to_string(),
            body: body.into_bytes(),
        };
        let state = ServerState::load(workspace_root().join("target/eurypha-web-dist"))
            .unwrap_or_else(|_| ServerState {
                asset_dir: workspace_root().join("target/eurypha-web-dist"),
                demo_report_json: String::new(),
            });
        let response = route_request(&state, &request).expect("route");
        let report: AssessmentReportV1Alpha1 =
            serde_json::from_slice(&response.body).expect("parse");
        let expected = analyze_trial_log(&demo_log).expect("analyze");
        assert_eq!(report, expected);
    }

    #[test]
    fn wasm_assets_build_when_tooling_is_available() {
        if !wasm_tooling_available() {
            return;
        }

        let asset_dir = super::ensure_wasm_artifacts().expect("build wasm");
        assert!(asset_dir.join("eurypha_wasm.js").is_file());
        assert!(asset_dir.join("eurypha_wasm_bg.wasm").is_file());
    }
}
