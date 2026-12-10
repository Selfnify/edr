use crate::meter::Meter;
use crate::protocol::{read_header, safe_join, ACK};
use crate::terminal;
use crate::ui::Ui;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub async fn receive(port: u16, out: PathBuf) -> Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("cannot listen on port {port}"))?;

    let _echo = terminal::EchoGuard::disable();
    let meter = Meter::new();
    let ui = Ui::new(meter.clone(), "network", "moved");
    ui.start_ticker();
    ui.println(format!(
        "Listening on port {port}, saving to {}",
        out.display()
    ));

    serve(listener, out, meter, ui).await
}

pub async fn serve(listener: TcpListener, out: PathBuf, meter: Meter, ui: Arc<Ui>) -> Result<()> {
    loop {
        let (stream, peer) = listener.accept().await?;
        let ui = ui.clone();
        let meter = meter.clone();
        let out = out.clone();
        tokio::spawn(async move {
            if let Err(e) = receive_one(stream, &out, &meter, &ui).await {
                ui.warn(format!("from {peer}: {e:#}"));
            }
        });
    }
}

async fn receive_one(mut stream: TcpStream, out: &Path, meter: &Meter, ui: &Ui) -> Result<()> {
    let header = read_header(&mut stream).await?;
    let dest = safe_join(out, &header.rel_path)?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }

    let id = ui.file_started(&header.rel_path, header.size);
    let result = store(&mut stream, &dest, header.size, meter, ui, id).await;
    ui.file_finished(id, result.is_ok());

    result.with_context(|| format!("receiving {}", header.rel_path))?;
    stream.write_all(&[ACK]).await?;
    Ok(())
}

async fn store(
    stream: &mut TcpStream,
    dest: &Path,
    size: u64,
    meter: &Meter,
    ui: &Ui,
    id: usize,
) -> Result<()> {
    let mut file = fs::File::create(dest)
        .await
        .with_context(|| format!("cannot create {}", dest.display()))?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut remaining = size;
    while remaining > 0 {
        let want = remaining.min(buf.len() as u64) as usize;
        let n = stream.read(&mut buf[..want]).await?;
        if n == 0 {
            bail!("connection closed before the file was complete");
        }
        file.write_all(&buf[..n]).await?;
        remaining -= n as u64;
        meter.add(n as u64);
        ui.add_bytes(id, n as u64);
    }
    file.flush().await?;
    Ok(())
}
