use crate::meter::Meter;
use crate::sender::{collect_jobs, Job};
use crate::terminal;
use crate::ui::Ui;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use tokio::fs::{self, File};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use walkdir::WalkDir;

pub async fn copy_back(paths: Vec<PathBuf>, dest: PathBuf, move_files: bool) -> Result<()> {
    let _echo = terminal::EchoGuard::disable();
    let jobs = collect_jobs(&paths)?;
    let total = jobs.len();

    let meter = Meter::new();
    let verb = if move_files { "moved" } else { "copied" };
    let ui = Ui::new(meter.clone(), "speed", verb);
    ui.start_ticker();

    let handles: Vec<_> = jobs
        .into_iter()
        .map(|job| {
            let ui = ui.clone();
            let meter = meter.clone();
            let dest = dest.clone();
            tokio::spawn(async move { copy_one(job, &dest, &meter, &ui, move_files).await })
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

    if move_files && failed == 0 {
        remove_empty_dirs(&paths);
    }

    let summary = if move_files { "Moved" } else { "Copied" };
    ui.summary(summary, total - failed, failed);
    if failed > 0 {
        bail!("{failed} file(s) failed to copy");
    }
    Ok(())
}

async fn copy_one(job: Job, dest: &Path, meter: &Meter, ui: &Ui, move_files: bool) -> Result<()> {
    let target = dest.join(&job.rel);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .await
            .with_context(|| format!("cannot create {}", parent.display()))?;
    }

    if let (Ok(a), Ok(b)) = (std::fs::canonicalize(&job.path), std::fs::canonicalize(&target)) {
        if a == b {
            bail!("refusing to copy {} onto itself", job.rel);
        }
    }

    let mut src = File::open(&job.path)
        .await
        .with_context(|| format!("cannot open {}", job.path.display()))?;
    let mut out = File::create(&target)
        .await
        .with_context(|| format!("cannot create {}", target.display()))?;

    let id = ui.file_started(&job.rel, job.size);
    let result = match copy_bytes(&mut src, &mut out, meter, ui, id).await {
        Ok(()) if move_files => {
            drop(out);
            drop(src);
            finish_move(&job, &target).await
        }
        other => other,
    };
    ui.file_finished(id, result.is_ok());
    result.with_context(|| format!("copying {}", job.rel))
}

async fn finish_move(job: &Job, target: &Path) -> Result<()> {
    let copied = fs::metadata(target)
        .await
        .with_context(|| format!("cannot check {}", target.display()))?
        .len();
    if copied != job.size {
        bail!("size mismatch for {}, original kept", job.rel);
    }
    fs::remove_file(&job.path)
        .await
        .with_context(|| format!("cannot remove original {}", job.path.display()))?;
    Ok(())
}

fn remove_empty_dirs(paths: &[PathBuf]) {
    for p in paths {
        if !p.is_dir() {
            continue;
        }
        for entry in WalkDir::new(p).contents_first(true).into_iter().flatten() {
            if entry.file_type().is_dir() {
                let _ = std::fs::remove_dir(entry.path());
            }
        }
    }
}

async fn copy_bytes(
    src: &mut File,
    out: &mut File,
    meter: &Meter,
    ui: &Ui,
    id: usize,
) -> Result<()> {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = src.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).await?;
        meter.add(n as u64);
        ui.add_bytes(id, n as u64);
    }
    out.flush().await?;
    Ok(())
}
