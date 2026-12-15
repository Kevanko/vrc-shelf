//! The first line holds the project summary. Every remaining asset occupies
//! one compact JSON line so thumbnail lookups need only a single short read.
use super::*;
use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
#[derive(Default)]
pub struct Index {
    pub info: Value,
    file: Option<Mutex<fs::File>>,
    spans: Vec<(u64, usize)>,
}
impl Index {
    pub fn save(mut data: Value) -> std::io::Result<Self> {
        let tmp = home().join(format!("index-{}.tmp", std::process::id()));
        let mut w = BufWriter::new(fs::File::create(&tmp)?);
        let items = data.as_object_mut().unwrap().remove("items").unwrap();
        write!(w, "{{\"info\":{},\"items\":[", data)?;
        for (i, item) in items.as_array().unwrap().iter().enumerate() {
            if i > 0 {
                w.write_all(b",")?
            }
            w.write_all(b"\n")?;
            serde_json::to_writer(&mut w, item)?;
        }
        w.write_all(b"\n]}")?;
        w.flush()?;
        drop(w);
        let index = Self::load(&tmp)?;
        fs::rename(tmp, home().join("index.json"))?;
        Ok(index)
    }
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let invalid = || std::io::Error::other("Повреждён индекс");
        let mut r = BufReader::new(fs::File::open(path)?);
        let mut header = String::new();
        let mut offset = r.read_line(&mut header)? as u64;
        let info: Value = serde_json::from_str(
            header
                .strip_prefix("{\"info\":")
                .and_then(|s| s.strip_suffix(",\"items\":[\n"))
                .ok_or_else(invalid)?,
        )?;
        let mut spans = Vec::new();
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let len = r.read_until(b'\n', &mut buf)?;
            if buf == b"]}" {
                break;
            }
            if len < 3 || buf[0] != b'[' {
                return Err(invalid());
            }
            spans.push((offset, len - if buf.ends_with(b",\n") { 2 } else { 1 }));
            offset += len as u64;
        }
        if info["total"].as_u64() != Some(spans.len() as u64) {
            return Err(invalid());
        }
        Ok(Self {
            info,
            file: Some(Mutex::new(r.into_inner())),
            spans,
        })
    }
    fn bytes(&self, start: u64, len: usize) -> Option<Vec<u8>> {
        let mut f = self.file.as_ref()?.lock().ok()?;
        let mut buf = vec![0; len];
        f.seek(SeekFrom::Start(start)).ok()?;
        f.read_exact(&mut buf).ok()?;
        Some(buf)
    }
    pub fn item(&self, i: usize) -> Value {
        self.spans
            .get(i)
            .and_then(|&(start, len)| self.bytes(start, len))
            .and_then(|buf| serde_json::from_slice(&buf).ok())
            .unwrap_or_default()
    }
    pub fn all(&self) -> Vec<u8> {
        if let (Some(&(a, _)), Some(&(b, n))) = (self.spans.first(), self.spans.last()) {
            if let Some(mut rows) = self.bytes(a - 1, (b - a) as usize + n + 2) {
                rows[0] = b'[';
                *rows.last_mut().unwrap() = b']';
                return rows;
            }
        }
        b"[]".to_vec()
    }
}
