use anyhow::{bail, Context, Result};
use std::path::{Component, Path, PathBuf};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const ACK: u8 = 0x06;

const MAX_PATH_LEN: usize = 4096;

pub struct Header {
    pub rel_path: String,
    pub size: u64,
}

pub async fn write_header<W: AsyncWrite + Unpin>(w: &mut W, h: &Header) -> Result<()> {
    let bytes = h.rel_path.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_PATH_LEN {
        bail!("path is empty or too long: {}", h.rel_path);
    }
    w.write_u32(bytes.len() as u32).await?;
    w.write_all(bytes).await?;
    w.write_u64(h.size).await?;
    Ok(())
}

pub async fn read_header<R: AsyncRead + Unpin>(r: &mut R) -> Result<Header> {
    let len = r.read_u32().await? as usize;
    if len == 0 || len > MAX_PATH_LEN {
        bail!("bad path length in header: {len}");
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).await?;
    let rel_path = String::from_utf8(buf).context("path in header is not UTF-8")?;
    let size = r.read_u64().await?;
    Ok(Header { rel_path, size })
}

pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    let mut dest = base.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(part) => dest.push(part),
            _ => bail!("unsafe path in transfer: {rel}"),
        }
    }
    Ok(dest)
}
