use crate::{checkpoint, paths, Progress};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::AtomicBool,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;

const MAGIC: &[u8; 8] = b"OMNIPK01";
pub const HEADER: u64 = 96;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum Codec {
    Store = 0,
    Lz4 = 1,
    Zstd = 2,
    Xz = 3,
    Weights = 4,
}
pub const CODECS: [Codec; 4] = [Codec::Store, Codec::Lz4, Codec::Zstd, Codec::Xz];

#[derive(Debug, Serialize)]
pub struct Proof {
    pub codec: Codec,
    pub logical_bytes: u64,
    pub archive_bytes: u64,
    pub original_sha256: String,
    pub restored_sha256: String,
    pub payload_sha256: String,
    pub compression_ms: Option<f64>,
    pub source_hash_ms: Option<f64>,
    pub sync_and_commit_ms: Option<f64>,
    pub verification_ms: f64,
    pub verified_unix_seconds: u64,
    pub preserved: &'static str,
    pub recovery: &'static str,
}

pub(crate) fn transfer(
    reader: &mut dyn Read,
    writer: &mut dyn Write,
    limit: u64,
    stop: &AtomicBool,
    stage: &str,
    progress: Progress<'_>,
) -> Result<(u64, [u8; 32])> {
    let mut buf = vec![0; crate::control::block()];
    let mut sha = Sha256::new();
    let mut bytes = 0u64;
    loop {
        checkpoint(stop)?;
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes = bytes.checked_add(n as u64).context("Byte count overflow")?;
        ensure!(bytes <= limit, "Size exceeds verified bounds");
        crate::control::admit(n as u64, stop)?;
        writer.write_all(&buf[..n])?;
        sha.update(&buf[..n]);
        crate::control::account(n as u64);
        progress(stage, bytes);
    }
    Ok((bytes, sha.finalize().into()))
}

// Four byte lanes group equal-significance bytes of common weight formats.
// The final block can have any length. Hashing always covers the original order.
fn weight_blocks(
    mut input: impl Read,
    mut output: impl Write,
    size: u64,
    decode: bool,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<(u64, [u8; 32])> {
    let mut plain = vec![0u8; 65536];
    let mut lanes = vec![0u8; 65536];
    let mut hash = Sha256::new();
    let mut n = 0;
    while n < size {
        checkpoint(stop)?;
        let len = (size - n).min(65536) as usize;
        if decode {
            input.read_exact(&mut lanes[..len])?
        } else {
            input.read_exact(&mut plain[..len])?
        }
        let mut j = 0;
        for lane in 0..4 {
            for i in (lane..len).step_by(4) {
                if decode {
                    plain[i] = lanes[j]
                } else {
                    lanes[j] = plain[i]
                }
                j += 1;
            }
        }
        crate::control::admit(len as u64, stop)?;
        hash.update(&plain[..len]);
        output.write_all(if decode { &plain[..len] } else { &lanes[..len] })?;
        n += len as u64;
        crate::control::account(len as u64);
        progress(
            if decode {
                "Verifying model bytes"
            } else {
                "Separating weight bytes"
            },
            n,
        );
    }
    ensure!(
        input.read(&mut [0u8])? == 0,
        "Model size differs from header"
    );
    Ok((n, hash.finalize().into()))
}

pub(crate) fn encode<R: Read, W: Write>(
    codec: Codec,
    input: &mut R,
    out: &mut W,
    limit: u64,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<(u64, [u8; 32])> {
    macro_rules! run {
        ($enc:expr) => {{
            let mut enc = $enc;
            let stats = transfer(input, &mut enc, limit, stop, "Compressing", progress)?;
            enc.finish()?;
            stats
        }};
    }
    Ok(match codec {
        Codec::Weights => {
            let mut enc = zstd::stream::write::Encoder::new(out, 3)?;
            let result = weight_blocks(input, &mut enc, limit, false, stop, progress)?;
            enc.finish()?;
            result
        }
        Codec::Store => transfer(input, out, limit, stop, "Copying", progress)?,
        Codec::Lz4 => run!(lz4_flex::frame::FrameEncoder::new(out)),
        Codec::Zstd => run!(zstd::stream::write::Encoder::new(out, 3)?),
        Codec::Xz => run!(xz2::write::XzEncoder::new(out, 3)),
    })
}

pub(crate) fn decode<R: Read, W: Write>(
    codec: Codec,
    input: R,
    out: &mut W,
    limit: u64,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<(u64, [u8; 32])> {
    let mut reader: Box<dyn Read + '_> = match codec {
        Codec::Weights => {
            let mut d = zstd::stream::read::Decoder::new(input)?;
            d.window_log_max(23)?;
            return weight_blocks(d, out, limit, true, stop, progress);
        }
        Codec::Store => Box::new(input),
        Codec::Lz4 => Box::new(lz4_flex::frame::FrameDecoder::new(input)),
        Codec::Zstd => {
            let mut d = zstd::stream::read::Decoder::new(input)?;
            d.window_log_max(23)?;
            Box::new(d)
        }
        Codec::Xz => Box::new(xz2::read::XzDecoder::new_stream(
            input,
            xz2::stream::Stream::new_stream_decoder(64 * 1024 * 1024, 0)?,
        )),
    };
    transfer(
        &mut reader,
        out,
        limit,
        stop,
        "Verifying decoded bytes",
        progress,
    )
}

fn space(dir: &Path, need: u64) -> Result<()> {
    require_space(fs2::available_space(dir)?, need)
}
fn require_space(available: u64, need: u64) -> Result<()> {
    ensure!(
        available >= need.saturating_add(1 << 20),
        "Insufficient destination working space"
    );
    Ok(())
}

pub fn pack(
    root: &Path,
    source: &Path,
    dest: &Path,
    codec: Codec,
    expected: Option<&str>,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Proof> {
    ensure!(
        paths::content_allowed(source),
        "Content type or path is excluded"
    );
    ensure!(
        dest.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("omni")),
        "Choose an .omni destination"
    );
    let (dir, dest) = paths::new_output(dest)?;
    let mut src = omnipack_platform::open_read(root, source)?;
    if codec == Codec::Weights {
        crate::models::inspect(source)?;
    }
    let size = src.metadata()?.len();
    // Output size depends on the codec. Highly compressible inputs can be much
    // larger than the available scratch space. Failed writes discard the temp file.
    space(&dir.path, HEADER)?;
    let hash_start = Instant::now();
    let (n, hash) = transfer(
        &mut src,
        &mut io::sink(),
        size,
        stop,
        "Hashing source",
        progress,
    )?;
    ensure!(
        n == size && expected.is_none_or(|h| h == hex::encode(hash)),
        "Source changed since approval"
    );
    let initial_hash_ms = hash_start.elapsed().as_secs_f64() * 1000.;
    src.rewind()?;
    let mut tmp = NamedTempFile::new_in(&dir.path)?;
    tmp.write_all(&[0; HEADER as usize])?;
    let start = Instant::now();
    let (n2, h2) = encode(codec, &mut src, tmp.as_file_mut(), size, stop, progress)?;
    ensure!(n2 == n && h2 == hash, "Source changed during compression");
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let stored = tmp.as_file().metadata()?.len() - HEADER;
    tmp.as_file_mut().seek(SeekFrom::Start(HEADER))?;
    let (_, payload) = transfer(
        tmp.as_file_mut(),
        &mut io::sink(),
        stored,
        stop,
        "Hashing payload",
        progress,
    )?;
    let f = tmp.as_file_mut();
    f.rewind()?;
    f.write_all(MAGIC)?;
    f.write_all(&[codec as u8, 0, 0, 0, 0, 0, 0, 0])?;
    f.write_all(&size.to_le_bytes())?;
    f.write_all(&stored.to_le_bytes())?;
    f.write_all(&hash)?;
    f.write_all(&payload)?;
    let flush = Instant::now();
    f.sync_all()?;
    let flush_ms = flush.elapsed().as_secs_f64() * 1000.;
    f.rewind()?;
    let mut proof = unpack_stream(f, &mut io::sink(), None, stop, progress)?;
    ensure!(
        proof.original_sha256 == hex::encode(hash),
        "Verification mismatch"
    );
    src.rewind()?;
    let rehash = Instant::now();
    let check = transfer(
        &mut src,
        &mut io::sink(),
        size,
        stop,
        "Rechecking source",
        progress,
    )?;
    ensure!(check == (n, hash), "Source changed before commit");
    checkpoint(stop)?;
    proof.source_hash_ms = Some(initial_hash_ms + rehash.elapsed().as_secs_f64() * 1000.);
    let commit = Instant::now();
    tmp.persist_noclobber(&dest)
        .context("Cannot commit verified archive")?;
    proof.sync_and_commit_ms = Some(flush_ms + commit.elapsed().as_secs_f64() * 1000.);
    proof.compression_ms = Some(ms);
    Ok(proof)
}

fn unpack_stream(
    f: &mut File,
    out: &mut impl Write,
    destination: Option<&Path>,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Proof> {
    let start = Instant::now();
    let mut h = [0; HEADER as usize];
    f.read_exact(&mut h).context("Truncated archive header")?;
    ensure!(
        &h[..8] == MAGIC && h[9..16] == [0; 7],
        "Invalid archive magic, version or flags"
    );
    let codec = if h[8] == 4 {
        Codec::Weights
    } else {
        *CODECS.get(h[8] as usize).context("Unsupported codec")?
    };
    let size = u64::from_le_bytes(h[16..24].try_into()?);
    let packed = u64::from_le_bytes(h[24..32].try_into()?);
    ensure!(
        packed <= size.saturating_add(size / 50).saturating_add(4096)
            && (codec != Codec::Store || packed == size)
            && packed.checked_add(HEADER) == Some(f.metadata()?.len()),
        "Invalid archive bounds"
    );
    if let Some(dir) = destination {
        space(dir, size)?;
    }
    let (_, payload) = transfer(
        f,
        &mut io::sink(),
        packed,
        stop,
        "Verifying payload",
        progress,
    )?;
    ensure!(payload[..] == h[64..96], "Compressed payload hash mismatch");
    f.seek(SeekFrom::Start(HEADER))?;
    let (actual, restored) = decode(codec, f.take(packed), out, size, stop, progress)?;
    ensure!(
        actual == size && restored[..] == h[32..64],
        "Restored content verification failed"
    );
    Ok(Proof {
        codec,
        logical_bytes: size,
        archive_bytes: HEADER + packed,
        original_sha256: hex::encode(&h[32..64]),
        restored_sha256: hex::encode(restored),
        payload_sha256: hex::encode(payload),
        compression_ms: None,
        source_hash_ms: None,
        sync_and_commit_ms: None,
        verification_ms: start.elapsed().as_secs_f64() * 1000.,
        verified_unix_seconds: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        preserved: "Default data stream only",
        recovery: "omnirestore ARCHIVE NEW_FILE",
    })
}

pub fn recover(
    source: &Path,
    dest: Option<&Path>,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Proof> {
    recover_checked(source, dest, None, stop, progress)
}
pub fn recover_checked(
    source: &Path,
    dest: Option<&Path>,
    expected: Option<&str>,
    stop: &AtomicBool,
    progress: Progress<'_>,
) -> Result<Proof> {
    let source = paths::absolute(source)?;
    let mut src =
        omnipack_platform::open_read(source.parent().context("Choose an archive")?, &source)?;
    if let Some(dest) = dest {
        if !paths::content_allowed(dest) {
            bail!("Choose a supported data-file extension for the new copy");
        }
        let (dir, dest) = paths::new_output(dest)?;
        let mut tmp = NamedTempFile::new_in(&dir.path)?;
        let proof = unpack_stream(&mut src, tmp.as_file_mut(), Some(&dir.path), stop, progress)?;
        ensure!(
            expected.is_none_or(|v| v == proof.restored_sha256),
            "Archive differs from the recovery vault record"
        );
        tmp.as_file().sync_all()?;
        checkpoint(stop)?;
        tmp.persist_noclobber(dest)?;
        Ok(proof)
    } else {
        unpack_stream(&mut src, &mut io::sink(), None, stop, progress)
    }
}

#[cfg(test)]
mod space_tests {
    use super::require_space;
    #[test]
    fn preserves_working_margin() {
        assert!(require_space(0, 1).is_err());
        assert!(require_space((1 << 20) + 9, 10).is_err());
        assert!(require_space((1 << 20) + 10, 10).is_ok());
    }
}
