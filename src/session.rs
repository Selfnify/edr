use crate::meter::Meter;
use crate::receiver;
use crate::sender;
use crate::terminal;
use crate::ui::Ui;
use anyhow::{bail, Context, Result};
use rand::Rng;
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::time::Duration;
use tokio::fs;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UdpSocket};

const CONTROL_PORT: u16 = 7878;
const DISCOVERY_PORT: u16 = 7879;
const DATA_PORT: u16 = 7880;

pub async fn make_share() -> Result<()> {
    crate::firewall::ensure_open();
    let id = rand::rng().random_range(10_000..100_000).to_string();

    let control = TcpListener::bind(("0.0.0.0", CONTROL_PORT))
        .await
        .with_context(|| format!("cannot listen on port {CONTROL_PORT} (is another share running?)"))?;
    let discovery = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT))
        .await
        .with_context(|| format!("cannot listen on port {DISCOVERY_PORT} (is another share running?)"))?;
    tokio::spawn(answer_discovery(discovery, id.clone()));

    println!("Share ID: {id}");
    println!("On the other device, run:  edr connect {id}");
    println!("Waiting for someone to connect...");

    loop {
        let (stream, peer) = control.accept().await?;
        let (read_half, mut write_half) = stream.into_split();
        let mut reader = BufReader::new(read_half);

        let hello = match read_line(&mut reader).await {
            Ok(line) => line,
            Err(_) => continue,
        };
        let mut parts = hello.split_whitespace();
        let data_port = match (parts.next(), parts.next(), parts.next()) {
            (Some("HELLO"), Some(given), Some(port)) if given == id.as_str() => port.parse::<u16>().ok(),
            _ => None,
        };
        let Some(data_port) = data_port else {
            write_half.write_all(b"NO\n").await.ok();
            continue;
        };
        write_half.write_all(b"OK\n").await?;
        let data_addr = format!("{}:{}", peer.ip(), data_port);

        let answer = prompt_async("What folder do you want to send? ").await?;
        let folder = expand_path(&answer);
        if !folder.exists() {
            bail!("{} does not exist", folder.display());
        }
        let jobs = sender::collect_jobs(&[folder])?;
        let total = jobs.len();

        let ready = read_line(&mut reader).await?;
        if ready != "READY" {
            bail!("the other device did not confirm where to save");
        }

        let _echo = terminal::EchoGuard::disable();
        let meter = Meter::new();
        let ui = Ui::new(meter.clone(), "network", "moved");
        ui.start_ticker();

        let failed = sender::transfer_all(jobs, &data_addr, &meter, &ui).await;
        write_half
            .write_all(format!("DONE {} {}\n", total - failed, failed).as_bytes())
            .await?;
        ui.summary("Transferred", total - failed, failed);
        return Ok(());
    }
}

pub async fn connect(id: String, host: Option<String>) -> Result<()> {
    crate::firewall::ensure_open();
    if id.len() != 5 || !id.chars().all(|c| c.is_ascii_digit()) {
        bail!("the share ID must be 5 digits");
    }
    let host = match host {
        Some(h) => h,
        None => discover(&id).await?,
    };

    let data = TcpListener::bind(("0.0.0.0", DATA_PORT))
        .await
        .with_context(|| format!("cannot listen on port {DATA_PORT} (is another connect running?)"))?;
    let data_port = DATA_PORT;

    let stream = TcpStream::connect((host.as_str(), CONTROL_PORT))
        .await
        .with_context(|| format!("cannot reach {host}:{CONTROL_PORT}"))?;
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    write_half
        .write_all(format!("HELLO {id} {data_port}\n").as_bytes())
        .await?;
    if read_line(&mut reader).await? != "OK" {
        bail!("the share was not accepted, check the ID");
    }

    let answer = prompt_async("Where should the folder go? ").await?;
    let dest = expand_path(&answer);
    fs::create_dir_all(&dest)
        .await
        .with_context(|| format!("cannot create {}", dest.display()))?;
    write_half.write_all(b"READY\n").await?;

    let _echo = terminal::EchoGuard::disable();
    let meter = Meter::new();
    let ui = Ui::new(meter.clone(), "network", "moved");
    ui.start_ticker();
    let serve_task = tokio::spawn(receiver::serve(data, dest, meter.clone(), ui.clone()));

    let done = read_line(&mut reader).await?;
    serve_task.abort();
    let parts: Vec<&str> = done.split_whitespace().collect();
    let (ok, failed) = match parts.as_slice() {
        ["DONE", ok, failed] => (ok.parse::<usize>()?, failed.parse::<usize>()?),
        _ => bail!("unexpected reply from the other device: {done}"),
    };
    ui.summary("Transferred", ok, failed);
    Ok(())
}

async fn answer_discovery(socket: UdpSocket, id: String) {
    let mut buf = [0u8; 64];
    let wanted = format!("EDR-FIND {id}");
    let reply = format!("EDR-HERE {id}");
    loop {
        let Ok((n, peer)) = socket.recv_from(&mut buf).await else {
            continue;
        };
        if String::from_utf8_lossy(&buf[..n]).trim() == wanted {
            let _ = socket.send_to(reply.as_bytes(), peer).await;
        }
    }
}

async fn discover(id: &str) -> Result<String> {
    let socket = UdpSocket::bind(("0.0.0.0", 0)).await?;
    socket.set_broadcast(true)?;
    let message = format!("EDR-FIND {id}");
    let expected = format!("EDR-HERE {id}");
    let mut buf = [0u8; 64];
    for _ in 0..10 {
        socket
            .send_to(message.as_bytes(), (Ipv4Addr::BROADCAST, DISCOVERY_PORT))
            .await?;
        if let Ok(Ok((n, peer))) =
            tokio::time::timeout(Duration::from_secs(1), socket.recv_from(&mut buf)).await
        {
            if String::from_utf8_lossy(&buf[..n]).trim() == expected {
                return Ok(peer.ip().to_string());
            }
        }
    }
    bail!("no share with ID {id} found on this network (try --host <ip>)")
}

async fn read_line<R: AsyncBufReadExt + Unpin>(reader: &mut R) -> Result<String> {
    let mut line = String::new();
    let n = reader.read_line(&mut line).await?;
    if n == 0 {
        bail!("connection closed");
    }
    Ok(line.trim().to_string())
}

async fn prompt_async(question: &str) -> Result<String> {
    let question = question.to_string();
    let answer = tokio::task::spawn_blocking(move || terminal::prompt(&question)).await??;
    Ok(answer)
}

fn expand_path(input: &str) -> PathBuf {
    let trimmed = input.trim().trim_matches(|c| c == '\'' || c == '"');
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(trimmed)
}
