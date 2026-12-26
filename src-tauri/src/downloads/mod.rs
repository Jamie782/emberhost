//! Verified, cancellable downloads over HTTPS.

use crate::{core::Core, error::{AppError, Result}};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha1::Digest;
use std::{path::Path, time::{Duration, Instant}};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "algo", content = "hex", rename_all = "lowercase")]
pub enum Checksum {
    Md5(String),
    Sha1(String),
    Sha256(String),
    Sha512(String),
}

impl Checksum {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Md5(_) => "MD5",
            Self::Sha1(_) => "SHA-1",
            Self::Sha256(_) => "SHA-256",
            Self::Sha512(_) => "SHA-512",
        }
    }
    fn expected(&self) -> &str {
        match self {
            Self::Md5(h) | Self::Sha1(h) | Self::Sha256(h) | Self::Sha512(h) => h,
        }
    }
    fn hasher(&self) -> Hasher {
        match self {
            Self::Md5(_) => Hasher::Md5(Default::default()),
            Self::Sha1(_) => Hasher::Sha1(Default::default()),
            Self::Sha256(_) => Hasher::Sha256(Default::default()),
            Self::Sha512(_) => Hasher::Sha512(Default::default()),
        }
    }
}

enum Hasher {
    Md5(md5::Md5),
    Sha1(sha1::Sha1),
    Sha256(sha2::Sha256),
    Sha512(sha2::Sha512),
}
impl Hasher {
    fn update(&mut self, b: &[u8]) {
        match self {
            Self::Md5(h) => h.update(b),
            Self::Sha1(h) => h.update(b),
            Self::Sha256(h) => h.update(b),
            Self::Sha512(h) => h.update(b),
        }
    }
    fn finish(self) -> String {
        match self {
            Self::Md5(h) => hex::encode(h.finalize()),
            Self::Sha1(h) => hex::encode(h.finalize()),
            Self::Sha256(h) => hex::encode(h.finalize()),
            Self::Sha512(h) => hex::encode(h.finalize()),
        }
    }
}

fn hash_with(path: &Path, mut h: Hasher) -> Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = std::io::Read::read(&mut f, &mut buf)?;
        if n == 0 {
            return Ok(h.finish());
        }
        h.update(&buf[..n]);
    }
}

pub fn sha256_file(path: &Path) -> Result<String> {
    hash_with(path, Hasher::Sha256(Default::default()))
}
pub fn sha512_file(path: &Path) -> Result<String> {
    hash_with(path, Hasher::Sha512(Default::default()))
}

pub type Progress<'a> = &'a (dyn Fn(u64, Option<u64>) + Send + Sync);

/// Download to `dest`. The file only appears under its final name once it is
/// complete and, when the provider publishes a checksum, verified.
pub async fn fetch(
    core: &Core,
    url: &str,
    dest: &Path,
    checksum: Option<&Checksum>,
    cancel: &CancellationToken,
    progress: Progress<'_>,
) -> Result<()> {
    if !url.starts_with("https://") {
        return Err(AppError::new("insecure", "Refused a download that does not use HTTPS."));
    }
    if let Some(p) = dest.parent() {
        tokio::fs::create_dir_all(p).await?;
    }
    let tmp = dest.with_extension(format!("{}.part", uuid::Uuid::new_v4().simple()));
    let mut attempt = 0;
    let result = loop {
        attempt += 1;
        let r = tokio::select! {
            _ = cancel.cancelled() => Err(AppError::cancelled()),
            r = once(core, url, &tmp, checksum, progress) => r,
        };
        match r {
            // Only network trouble is worth retrying; a bad checksum is not.
            Err(e) if e.code == "network" && attempt < 3 => {
                log::warn!("download attempt {attempt} failed: {e}");
                tokio::time::sleep(Duration::from_secs(attempt)).await;
            }
            r => break r,
        }
    };
    match result {
        Ok(()) => Ok(tokio::fs::rename(&tmp, dest).await?),
        Err(e) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            Err(e)
        }
    }
}

async fn once(core: &Core, url: &str, tmp: &Path, checksum: Option<&Checksum>, progress: Progress<'_>) -> Result<()> {
    log::debug!("GET {url}");
    let res = core.http.get(url).send().await?.error_for_status()?;
    let total = res.content_length();
    let mut file = tokio::fs::File::create(tmp).await?;
    let mut hasher = checksum.map(Checksum::hasher);
    let mut stream = res.bytes_stream();
    let (mut got, mut last) = (0u64, Instant::now());
    progress(0, total);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        if let Some(h) = &mut hasher {
            h.update(&chunk);
        }
        got += chunk.len() as u64;
        if last.elapsed() > Duration::from_millis(100) {
            progress(got, total);
            last = Instant::now();
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    progress(got, total);
    if total.is_some_and(|t| t != got) {
        return Err(AppError::new("network", "The download ended early."));
    }
    if let (Some(h), Some(c)) = (hasher, checksum) {
        if !h.finish().eq_ignore_ascii_case(c.expected()) {
            return Err(AppError::new(
                "checksum",
                format!("The downloaded file does not match its published {} checksum, so it was discarded.", c.label()),
            ));
        }
    }
    Ok(())
}

pub async fn json<T: serde::de::DeserializeOwned>(core: &Core, url: &str) -> Result<T> {
    log::debug!("GET {url}");
    Ok(core.http.get(url).send().await?.error_for_status()?.json().await?)
}

pub async fn text(core: &Core, url: &str) -> Result<String> {
    log::debug!("GET {url}");
    Ok(core.http.get(url).send().await?.error_for_status()?.text().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_known_vectors() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f");
        std::fs::write(&p, "abc").unwrap();
        assert_eq!(sha256_file(&p).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let c = Checksum::Sha1(String::new());
        assert_eq!(hash_with(&p, c.hasher()).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[tokio::test]
    async fn plain_http_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let core = Core::new(d.path(), std::sync::Arc::new(crate::events::NullSink)).unwrap();
        let e = fetch(&core, "http://example.com/a", &d.path().join("a"), None, &CancellationToken::new(), &|_, _| {}).await;
        assert_eq!(e.unwrap_err().code, "insecure");
    }
}
