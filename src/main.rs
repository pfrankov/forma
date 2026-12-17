//! A fixed, embedded site served only on IPv4 loopback. No filesystem paths
//! or listeners on other interfaces. Four workers bound the number of readers.
use std::{
    env,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn asset(path: &str) -> Option<(&'static str, &'static [u8])> {
    macro_rules! site {
        ($($url:literal => $name:literal, $mime:literal);+ $(;)?) => {
            match path {
                $($url=>Some(($mime,include_bytes!(concat!("../web/",$name)) as &[u8])),)+
                "/forma.wasm"=>Some(("application/wasm",include_bytes!(env!("FORMA_WASM")))),
                _=>None,
            }
        }
    }
    site! {
        "/" => "index.html","text/html; charset=utf-8";
        "/mark.svg" => "mark.svg","image/svg+xml";
        "/style.css" => "style.css","text/css; charset=utf-8";
        "/latin.woff2" => "latin.woff2","font/woff2";
        "/cyrillic.woff2" => "cyrillic.woff2","font/woff2";
        "/Manrope-OFL.txt" => "Manrope-OFL.txt","text/plain; charset=utf-8";
        "/app.js" => "app.js","text/javascript; charset=utf-8";
        "/starts.js" => "starts.js","text/javascript; charset=utf-8";
        "/credits.txt" => "credits.txt","text/plain; charset=utf-8";
        "/inspector.css" => "inspector.css","text/css; charset=utf-8";
        "/inspector.js" => "inspector.js","text/javascript; charset=utf-8";
        "/composition.js" => "composition.js","text/javascript; charset=utf-8";
        "/inspect-report.js" => "inspect-report.js","text/javascript; charset=utf-8";
        "/trace.js" => "trace.js","text/javascript; charset=utf-8";
        "/preview.js" => "preview.js","text/javascript; charset=utf-8";
        "/decisions.js" => "decisions.js","text/javascript; charset=utf-8";
        "/score.js" => "score.js","text/javascript; charset=utf-8";
        "/modes.js" => "modes.js","text/javascript; charset=utf-8";
        "/library.js" => "library.js","text/javascript; charset=utf-8";
        "/profile.js" => "profile.js","text/javascript; charset=utf-8";
        "/audio.js" => "audio.js","text/javascript; charset=utf-8";
        "/settings.js" => "settings.js","text/javascript; charset=utf-8";
        "/processor.js" => "processor.js","text/javascript; charset=utf-8";
        "/curve.js" => "curve.js","text/javascript; charset=utf-8";
        "/motion.js" => "motion.js","text/javascript; charset=utf-8";
        "/studio.js" => "studio.js","text/javascript; charset=utf-8";
        "/field.js" => "field.js","text/javascript; charset=utf-8";
        "/filaments.js" => "filaments.js","text/javascript; charset=utf-8";
        "/scatter.js" => "scatter.js","text/javascript; charset=utf-8";
        "/art.js" => "art.js","text/javascript; charset=utf-8";
    }
}

fn request(stream: &mut TcpStream, host: &str) -> io::Result<()> {
    let limit = Duration::from_secs(3);
    let deadline = Instant::now() + limit;
    let mut bytes = [0u8; 8192];
    let mut used = 0;
    loop {
        let now = Instant::now();
        if now >= deadline || used == bytes.len() {
            return Ok(());
        }
        stream.set_read_timeout(Some(deadline - now))?;
        let n = stream.read(&mut bytes[used..])?;
        if n == 0 {
            return Ok(());
        }
        let start = used.saturating_sub(3);
        used += n;
        if bytes[start..used].windows(4).any(|s| s == b"\r\n\r\n") {
            break;
        }
    }
    stream.set_write_timeout(Some(limit))?;
    let mut lines = std::str::from_utf8(&bytes[..used]).unwrap_or("").lines();
    let mut parts = lines.next().unwrap_or("").split_ascii_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("").split('?').next().unwrap_or("");
    let mut hosts = lines
        .take_while(|s| !s.is_empty())
        .filter_map(|s| s.split_once(':'))
        .filter(|(k, _)| k.eq_ignore_ascii_case("host"))
        .map(|(_, v)| v.trim());
    let (status, mime, body) = if hosts.next() != Some(host) || hosts.next().is_some() {
        ("400 Bad Request", "text/plain", &b"Invalid host"[..])
    } else if !matches!(method, "GET" | "HEAD") {
        (
            "405 Method Not Allowed",
            "text/plain",
            &b"GET or HEAD only"[..],
        )
    } else if let Some((mime, body)) = asset(path) {
        ("200 OK", mime, body)
    } else {
        ("404 Not Found", "text/plain", &b"Not found"[..])
    };
    let headers = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nAllow: GET, HEAD\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: default-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; script-src 'self' 'wasm-unsafe-eval'; form-action 'none'\r\n\r\n",
        body.len()
    );
    stream.write_all(headers.as_bytes())?;
    if method != "HEAD" {
        stream.write_all(body)?;
    }
    Ok(())
}

fn serve(port: u16, parent: bool) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let host = listener.local_addr()?.to_string();
    println!("http://{host}/");
    io::stdout().flush()?;
    if parent {
        thread::spawn(|| {
            let mut buf = [0; 1];
            let _ = io::stdin().read(&mut buf);
            std::process::exit(0);
        });
    }
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for socket in listener.incoming() {
                    match socket {
                        Ok(mut stream) => {
                            let _ = request(&mut stream, &host);
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            });
        }
    });
    Ok(())
}
fn main() -> ExitCode {
    let mut port = 4764;
    let mut parent = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => match args.next().and_then(|s| s.parse::<u16>().ok()) {
                Some(n) => port = n,
                None => {
                    eprintln!("Expected a port from 0 to 65535");
                    return ExitCode::from(2);
                }
            },
            "--parent-pipe" => parent = true,
            "--help" | "-h" => {
                println!(
                    "Forma {VERSION}\nforma [--port NUMBER]\nLocal only. Default 4764, 0 picks a free port."
                );
                return ExitCode::SUCCESS;
            }
            _ => {
                eprintln!("Unknown option: {arg}");
                return ExitCode::from(2);
            }
        }
    }
    match serve(port, parent) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Forma: {e}");
            ExitCode::FAILURE
        }
    }
}
