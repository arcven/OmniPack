//! Read-only inspection of model headers. No tensor code or model loader is invoked.
use anyhow::{bail, ensure, Context, Result};
use serde::{
    de::{Error, MapAccess, Visitor},
    Deserialize, Deserializer,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    io::{Read, Seek},
    path::Path,
};
const MAX_HEADER: u64 = 8 << 20;
const MAX_ITEMS: u64 = 65_536;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tensor {
    dtype: String,
    shape: Vec<u64>,
    data_offsets: [u64; 2],
}
struct Header(BTreeMap<String, Tensor>);
impl<'de> Deserialize<'de> for Header {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Header;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a tensor header")
            }
            fn visit_map<M: MapAccess<'de>>(
                self,
                mut map: M,
            ) -> std::result::Result<Header, M::Error> {
                let mut tensors = BTreeMap::new();
                let mut metadata = false;
                while let Some(key) = map.next_key::<String>()? {
                    if key == "__metadata__" {
                        if metadata {
                            return Err(M::Error::custom("Duplicate metadata"));
                        }
                        metadata = true;
                        map.next_value::<BTreeMap<String, String>>()?;
                    } else {
                        if tensors.len() >= MAX_ITEMS as usize
                            || tensors.insert(key, map.next_value()?).is_some()
                        {
                            return Err(M::Error::custom("Duplicate tensor or header count limit"));
                        }
                    }
                }
                Ok(Header(tensors))
            }
        }
        d.deserialize_map(Entries)
    }
}
fn u32le(r: &mut impl Read) -> Result<u32> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b))
}
fn u64le(r: &mut impl Read) -> Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    Ok(u64::from_le_bytes(b))
}
fn product(shape: &[u64]) -> Result<u64> {
    shape
        .iter()
        .try_fold(1u64, |a, b| a.checked_mul(*b).context("Shape overflow"))
}
fn safetensors(file: &mut std::fs::File, size: u64) -> Result<Value> {
    let n = u64le(file)?;
    ensure!(
        n > 0 && n <= MAX_HEADER && 8 + n <= size,
        "Invalid or unsupported header length"
    );
    let mut data = vec![0; n as usize];
    file.read_exact(&mut data)?;
    ensure!(data.first() == Some(&b'{'), "Expected tensor header");
    let Header(tensors) = serde_json::from_slice(&data)?;
    let mut ranges = Vec::new();
    for t in tensors.values() {
        let width = match t.dtype.as_str() {
            "U8" | "I8" | "BOOL" | "F8_E4M3" | "F8_E5M2" => 1,
            "F16" | "BF16" | "U16" | "I16" => 2,
            "F32" | "I32" | "U32" => 4,
            "F64" | "I64" | "U64" => 8,
            _ => bail!("Unsupported tensor dtype"),
        };
        ensure!(t.shape.len() <= 32, "Unsupported tensor rank");
        let [start, end] = t.data_offsets;
        ensure!(
            product(&t.shape)?
                .checked_mul(width)
                .context("Tensor length overflow")?
                == end.checked_sub(start).context("Invalid tensor offset")?,
            "Invalid tensor extent"
        );
        ranges.push((start, end));
    }
    ranges.sort();
    let mut end = 0;
    for (a, b) in ranges {
        ensure!(a == end, "Tensor data has a gap or overlap");
        end = b;
    }
    ensure!(end == size - 8 - n, "Tensor payload length mismatch");
    Ok(
        json!({"format":"Safetensors","tensors":tensors.len(),"tensor_bytes":end,"header_bytes":8+n}),
    )
}
fn string(r: &mut impl Read) -> Result<String> {
    let n = u64le(r)?;
    ensure!(n <= 1 << 20, "String exceeds inspection budget");
    let mut b = vec![0; n as usize];
    r.read_exact(&mut b)?;
    Ok(String::from_utf8(b)?)
}
fn skip_value(r: &mut impl Read, ty: u32) -> Result<()> {
    let count = match ty {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4 | 5 | 6 => 4,
        10..=12 => 8,
        8 => {
            string(r)?;
            return Ok(());
        }
        _ => bail!("Unsupported GGUF metadata type"),
    };
    let mut b = [0u8; 8];
    r.read_exact(&mut b[..count])?;
    if ty == 7 {
        ensure!(b[0] <= 1, "Invalid boolean");
    }
    Ok(())
}
fn gguf(file: &mut std::fs::File, size: u64) -> Result<Value> {
    let mut r = (&mut *file).take(MAX_HEADER);
    let mut magic = [0; 4];
    r.read_exact(&mut magic)?;
    ensure!(
        &magic == b"GGUF" && u32le(&mut r)? == 3,
        "Only little-endian GGUF v3 is supported"
    );
    let count = u64le(&mut r)?;
    let keys = u64le(&mut r)?;
    ensure!(
        count <= MAX_ITEMS && keys <= MAX_ITEMS,
        "Header count exceeds inspection budget"
    );
    let mut alignment = 32u64;
    let mut seen = HashSet::new();
    for _ in 0..keys {
        let name = string(&mut r)?;
        ensure!(seen.insert(name.clone()), "Duplicate metadata key");
        let ty = u32le(&mut r)?;
        if name == "general.alignment" {
            ensure!(ty == 4, "Invalid alignment field");
            alignment = u32le(&mut r)? as u64;
            ensure!(
                alignment.is_power_of_two() && alignment <= 65536,
                "Unsupported alignment"
            );
        } else if ty == 9 {
            let item = u32le(&mut r)?;
            let n = u64le(&mut r)?;
            ensure!(n <= MAX_ITEMS, "Array exceeds inspection budget");
            for _ in 0..n {
                skip_value(&mut r, item)?;
            }
        } else {
            skip_value(&mut r, ty)?;
        }
    }
    seen.clear();
    let mut ranges = Vec::new();
    for _ in 0..count {
        let name = string(&mut r)?;
        ensure!(
            name.len() <= 64 && seen.insert(name),
            "Duplicate or unsupported tensor name"
        );
        let dims = u32le(&mut r)?;
        ensure!((1..=4).contains(&dims), "Invalid tensor rank");
        let shape = (0..dims)
            .map(|_| u64le(&mut r))
            .collect::<Result<Vec<_>>>()?;
        let (block, width) = match u32le(&mut r)? {
            0 => (1, 4),
            1 | 30 => (1, 2),
            2 => (32, 18),
            8 => (32, 34),
            _ => bail!("Unsupported GGUF tensor type"),
        };
        ensure!(
            shape.iter().all(|&x| x > 0) && shape[0] % block == 0,
            "Invalid tensor block dimensions"
        );
        let len = (product(&shape)? / block)
            .checked_mul(width)
            .context("Tensor length overflow")?;
        let offset = u64le(&mut r)?;
        ensure!(offset % alignment == 0, "Unaligned tensor");
        ranges.push((
            offset,
            offset.checked_add(len).context("Tensor bounds overflow")?,
        ));
    }
    let header = file.stream_position()?;
    let start = header.next_multiple_of(alignment);
    let mut last = 0;
    let mut total = 0;
    ranges.sort();
    for (a, b) in ranges {
        ensure!(
            a >= last && start.checked_add(b).is_some_and(|v| v <= size),
            "Overlapping or truncated tensor"
        );
        last = b;
        total += b - a;
    }
    Ok(json!({"format":"GGUF v3","tensors":count,"tensor_bytes":total,"header_bytes":header}))
}
pub fn inspect(path: &Path) -> Result<Value> {
    let p = crate::paths::absolute(path)?;
    let mut file = omnipack_platform::open_read(p.parent().context("Choose a model file")?, &p)?;
    let size = file.metadata()?.len();
    let mut value = match p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "safetensors" => safetensors(&mut file, size)?,
        "gguf" => gguf(&mut file, size)?,
        _ => bail!("Choose a supported .safetensors or .gguf file"),
    };
    value["path"] = json!(p);
    value["file_bytes"] = json!(size);
    Ok(value)
}
