//! Downloads the translation model: resumable, cancellable, and checked before use.

use sha2::{Digest, Sha256};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

pub struct Spec {
    pub url: &'static str,
    pub file: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// Hy-MT3-1.8B by Tencent, Apache-2.0.
pub const TRANSLATION_MODEL: Spec = Spec {
    url: "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/02969629feae5b30a9c084179517a5de188f8862/Hy-MT3-1.8B-Q4_K_M.gguf",
    file: "Hy-MT3-1.8B-Q4_K_M.gguf",
    size: 1_348_432_160,
    sha256: "bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942",
};

#[derive(Debug, PartialEq)]
pub enum Error {
    Cancelled,
    /// The file arrived whole but is not the expected one; it was deleted.
    Corrupt,
    Network(String),
    Disk(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Cancelled => write!(f, "Загрузка остановлена"),
            Error::Corrupt => write!(f, "Файл скачался с ошибкой. Скачайте его ещё раз"),
            Error::Network(e) => write!(f, "Загрузка прервалась. Нажмите ещё раз, она продолжится ({e})"),
            Error::Disk(e) => write!(f, "Не удалось записать файл. Проверьте место на диске ({e})"),
        }
    }
}

impl Spec {
    /// The finished file, if it is there. Only checked files ever get this name.
    pub fn installed(&self, dir: &Path) -> Option<PathBuf> {
        let path = dir.join(self.file);
        fs::metadata(&path).is_ok_and(|m| m.len() == self.size).then_some(path)
    }
}

pub fn fetch(spec: &Spec, dir: &Path, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<PathBuf, Error> {
    let disk = |e: io::Error| Error::Disk(e.to_string());
    if let Some(path) = spec.installed(dir) {
        return Ok(path);
    }
    fs::create_dir_all(dir).map_err(disk)?;
    let part = dir.join(format!("{}.part", spec.file));
    let mut have = fs::metadata(&part).map_or(0, |m| m.len());
    if have > spec.size {
        fs::remove_file(&part).map_err(disk)?;
        have = 0;
    }
    progress(have);

    if have < spec.size {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build()
            .into();
        let net = |e: ureq::Error| Error::Network(e.to_string());
        let mut request = agent.get(spec.url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let response = request.call().map_err(net)?;
        // a server that ignores the range sends the file from its start
        let resumed = response.status().as_u16() == 206;
        if !resumed {
            have = 0;
        }
        let mut out = OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part).map_err(disk)?;
        let mut body = response.into_body().into_reader();
        let mut buf = vec![0; 256 * 1024];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let n = body.read(&mut buf).map_err(|e| Error::Network(e.to_string()))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(disk)?;
            have += n as u64;
            progress(have);
        }
        out.sync_all().map_err(disk)?;
        if have < spec.size {
            return Err(Error::Network(format!("{have} / {}", spec.size)));
        }
    }

    if sha256(&part).map_err(disk)? != spec.sha256 {
        fs::remove_file(&part).map_err(disk)?;
        return Err(Error::Corrupt);
    }
    let path = dir.join(spec.file);
    fs::rename(&part, &path).map_err(disk)?;
    Ok(path)
}

fn sha256(path: &Path) -> io::Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        sync::mpsc,
    };

    const BODY: &[u8] = b"0123456789";
    const HASH: &str = "84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882";

    /// Serves BODY once, at most `limit` bytes of it, and reports the Range header it got.
    fn serve(limit: usize) -> (&'static str, mpsc::Receiver<Option<String>>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m", server.local_addr().unwrap()).leak();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut c, _) = server.accept().unwrap();
            let lines: Vec<String> = BufReader::new(c.try_clone().unwrap()).lines().map(|l| l.unwrap()).take_while(|l| !l.is_empty()).collect();
            let range = lines.iter().find_map(|l| l.to_lowercase().strip_prefix("range: bytes=").map(str::to_string));
            let from = range.as_ref().map_or(0, |r| r.trim_end_matches('-').parse().unwrap());
            let status = if range.is_some() { "206 Partial Content" } else { "200 OK" };
            write!(c, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", BODY.len() - from).unwrap();
            c.write_all(&BODY[from..(from + limit).min(BODY.len())]).unwrap();
            tx.send(range).unwrap();
        });
        (url, rx)
    }

    fn spec(url: &'static str, sha256: &'static str) -> Spec {
        Spec { url, file: "m.gguf", size: 10, sha256 }
    }

    #[test]
    fn downloads_then_resumes_after_a_cut() {
        let dir = tempfile::tempdir().unwrap();
        let go = AtomicBool::new(false);
        let (url, _rx) = serve(4);
        assert!(matches!(fetch(&spec(url, HASH), dir.path(), &go, |_| ()), Err(Error::Network(_))));
        assert_eq!(fs::read(dir.path().join("m.gguf.part")).unwrap(), b"0123");
        assert!(spec(url, HASH).installed(dir.path()).is_none());

        let (url, rx) = serve(10);
        let mut seen = Vec::new();
        let path = fetch(&spec(url, HASH), dir.path(), &go, |n| seen.push(n)).unwrap();
        assert_eq!(rx.recv().unwrap().as_deref(), Some("4-"));
        assert_eq!(fs::read(path).unwrap(), BODY);
        assert_eq!((seen[0], *seen.last().unwrap()), (4, 10));
        assert!(spec(url, HASH).installed(dir.path()).is_some());
    }

    #[test]
    fn a_wrong_file_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let (url, _rx) = serve(10);
        assert_eq!(fetch(&spec(url, "00"), dir.path(), &AtomicBool::new(false), |_| ()), Err(Error::Corrupt));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn cancel_stops_it() {
        let dir = tempfile::tempdir().unwrap();
        let (url, _rx) = serve(10);
        assert_eq!(fetch(&spec(url, HASH), dir.path(), &AtomicBool::new(true), |_| ()), Err(Error::Cancelled));
        assert!(spec(url, HASH).installed(dir.path()).is_none());
    }
}
