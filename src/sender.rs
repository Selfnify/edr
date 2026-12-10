use crate::meter::Meter;
use crate::protocol::{write_header, Header, ACK};
use crate::terminal;
use crate::ui::Ui;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use walkdir::WalkDir;

pub struct Job {
    pub path: PathBuf,
    pub rel: String,
    pub size: u64,
}

pub async fn send(paths: Vec<PathBuf>, to: String) -> Result<()> {
    let jobs = collect_jobs(&paths)?;
    let _echo = terminal::EchoGuard::disable();
    let total = jobs.len();

    let meter = Meter::new();
    let ui = Ui::new(meter.clone(), "network", "moved");
    ui.start_ticker();

    let failed = transfer_all(jobs, &to, &meter, &ui).await;

    ui.summary("Sent", total - failed, failed);
    if failed > 0 {
        bail!("{failed} file(s) failed to send");
    }
    Ok(())
}

pub async fn transfer_all(jobs: Vec<Job>, to: &str, meter: &Meter, ui: &Arc<Ui>) -> usize {
    let handles: Vec<_> = jobs
        .into_iter()
        .map(|job| {
            let ui = ui.clone();
            let meter = meter.clone();
            let to = to.to_string();
            tokio::spawn(async move { send_one(job, &to, &meter, &ui).await })
        })
        .collect();

    let mut failed = 0;
    for handle in handles {
        match handle.await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                failed += 1;
                ui.warn(format!("{e:#}"));
            }
            Err(e) => {
                failed += 1;
                ui.warn(e.to_string());
            }
        }
    }
    failed
}

pub fn collect_jobs(paths: &[PathBuf]) -> Result<Vec<Job>> {
    let mut jobs = Vec::new();
    for p in paths {
        let meta = std::fs::metadata(p).with_context(|| format!("cannot read {}", p.display()))?;
        if meta.is_file() {
            let name = p
                .file_name()
                .with_context(|| format!("no file name in {}", p.display()))?;
            jobs.push(Job {
                path: p.clone(),
                rel: name.to_string_lossy().into_owned(),
                size: meta.len(),
            });
        } else if meta.is_dir() {
            let base = p.parent().unwrap_or_else(|| Path::new(""));
            for entry in WalkDir::new(p).follow_links(false) {
                let entry = entry?;
                if !entry.file_type().is_file() {
                    continue;
                }
                let rel = entry
                    .path()
                    .strip_prefix(base)?
                    .to_string_lossy()
                    .replace('\\', "/");
                jobs.push(Job {
                    path: entry.path().to_path_buf(),
                    rel,
                    size: entry.metadata()?.len(),
                });
            }
        }
    }
    Ok(jobs)
}

async fn send_one(job: Job, to: &str, meter: &Meter, ui: &Ui) -> Result<()> {
    let file = File::open(&job.path)
        .await
        .with_context(|| format!("cannot open {}", job.path.display()))?;
    let id = ui.file_started(&job.rel, job.size);
    let result = transfer(file, &job, to, meter, ui, id).await;
    ui.file_finished(id, result.is_ok());
    result.with_context(|| format!("sending {}", job.rel))
}

async fn transfer(
    mut file: File,
    job: &Job,
    to: &str,
    meter: &Meter,
    ui: &Ui,
    id: usize,
) -> Result<()> {
    let mut stream = TcpStream::connect(to)
        .await
        .with_context(|| format!("cannot connect to {to}"))?;
    stream.set_nodelay(true)?;

    write_header(
        &mut stream,
        &Header {
            rel_path: job.rel.clone(),
            size: job.size,
        },
    )
    .await?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut sent: u64 = 0;
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        stream.write_all(&buf[..n]).await?;
        sent += n as u64;
        meter.add(n as u64);
        ui.add_bytes(id, n as u64);
    }
    if sent != job.size {
        bail!("{} changed while sending", job.rel);
    }
    stream.flush().await?;

    let mut ack = [0u8; 1];
    stream.read_exact(&mut ack).await?;
    if ack[0] != ACK {
        bail!("receiver did not confirm {}", job.rel);
    }
    Ok(())
}
