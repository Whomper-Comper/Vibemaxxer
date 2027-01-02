//! Follows a log file that another program writes.

use crate::wait::State;
use crate::wait::scan::{Hit, Scanner};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Bytes remembered to notice that the file was written anew.
const RECENT: usize = 64;
const ERROR_SHARING_VIOLATION: i32 = 32;

pub struct LogWatch {
    path: PathBuf,
    text: String,
    fail: Option<String>,
    scanner: Scanner,
    /// How far the file has been read, and the last bytes before that.
    read: u64,
    recent: Vec<u8>,
    /// The unfinished last line already had one of the texts at the previous look.
    seen: bool,
}

impl LogWatch {
    pub fn new(path: &Path, text: &str, fail: Option<&str>) -> Self {
        Self {
            path: path.to_path_buf(),
            text: text.to_string(),
            fail: fail.map(str::to_string),
            scanner: Scanner::new(text, fail),
            read: 0,
            recent: Vec::new(),
            seen: false,
        }
    }

    /// Reads what is new and says how things stand. The file may still be missing, may grow, and
    /// may be replaced.
    pub fn look(&mut self, left: Duration) -> State {
        let name = self.path.file_name().unwrap_or(self.path.as_os_str());
        let name = name.to_string_lossy().into_owned();
        match self.read_new() {
            Ok(Some(hit)) => return self.answer(hit, &name),
            Ok(None) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {
                self.start_over();
                return State::Waiting(format!("{name} does not exist"));
            }
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => {
                return State::Waiting(format!("{name} is locked by another program"));
            }
            Err(e) => return State::Waiting(format!("{name} cannot be read: {e}")),
        }
        // The last line may still be growing, so look once more before it decides.
        if let Some(hit) = self.scanner.unfinished() {
            if self.seen || left.is_zero() {
                return self.answer(hit, &name);
            }
            self.seen = true;
        }
        State::Waiting(match self.scanner.last_line() {
            Some(line) => format!("\"{}\" is not in {name}, which ends: {line}", self.text),
            None => format!("{name} is empty"),
        })
    }

    fn answer(&self, hit: Hit, name: &str) -> State {
        match hit {
            Hit::Found => State::Ready(format!("\"{}\" in {name}", self.text)),
            Hit::Failed(line) => State::Failed(line),
        }
    }

    fn start_over(&mut self) {
        *self = Self::new(&self.path, &self.text, self.fail.as_deref());
    }

    fn read_new(&mut self) -> io::Result<Option<Hit>> {
        let mut file = File::open(&self.path)?;
        let size = file.metadata()?.len();
        if !self.continues(&mut file, size)? {
            self.start_over();
        }
        file.seek(SeekFrom::Start(self.read))?;
        let mut new = file.take(size - self.read);
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = new.read(&mut buf)?;
            if n == 0 {
                return Ok(None);
            }
            self.read += n as u64;
            self.recent.extend_from_slice(&buf[..n]);
            let old = self.recent.len().saturating_sub(RECENT);
            self.recent.drain(..old);
            if let Some(hit) = self.scanner.feed(&buf[..n]) {
                return Ok(Some(hit));
            }
        }
    }

    /// False if the file was emptied, replaced or written anew since the last look, even if it is
    /// longer than before by now.
    fn continues(&self, file: &mut File, size: u64) -> io::Result<bool> {
        if size < self.read {
            return Ok(false);
        }
        let mut now = vec![0u8; self.recent.len()];
        file.seek(SeekFrom::Start(self.read - self.recent.len() as u64))?;
        file.read_exact(&mut now)?;
        Ok(now == self.recent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::decode::tests::utf16;
    use std::fs;
    use std::io::Write;

    const LATER: Duration = Duration::from_secs(60);

    struct Case {
        _tmp: tempfile::TempDir,
        path: PathBuf,
        watch: LogWatch,
    }

    fn case(text: &str, fail: Option<&str>) -> Case {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("my build.log");
        let watch = LogWatch::new(&path, text, fail);
        Case {
            _tmp: tmp,
            path,
            watch,
        }
    }

    impl Case {
        fn look(&mut self) -> State {
            self.watch.look(LATER)
        }

        fn append(&self, text: &[u8]) {
            let mut file = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.path)
                .unwrap();
            file.write_all(text).unwrap();
        }
    }

    fn ready() -> State {
        State::Ready("\"ready\" in my build.log".into())
    }

    #[test]
    fn a_file_that_appears_later_and_grows_is_followed() {
        let mut case = case("ready", Some("error"));
        assert_eq!(
            case.look(),
            State::Waiting("my build.log does not exist".into())
        );
        case.append(b"");
        assert_eq!(case.look(), State::Waiting("my build.log is empty".into()));
        case.append(b"starting\nserver REA");
        assert_eq!(
            case.look(),
            State::Waiting("\"ready\" is not in my build.log, which ends: server REA".into())
        );
        case.append(b"DY on 3000\n");
        assert_eq!(case.look(), ready());
    }

    #[test]
    fn text_that_is_already_there_counts() {
        let mut case = case("ready", None);
        case.append(b"ready\nshutting down\n");
        assert_eq!(case.look(), ready());
    }

    #[test]
    fn a_log_from_windows_powershell_is_read() {
        let mut case = case("ready", Some("fehler"));
        let log = utf16("Server läuft\r\nREADY\r\n", false);
        // An odd number of bytes, as another program may see them halfway through.
        case.append(&log[..31]);
        assert!(matches!(case.look(), State::Waiting(_)));
        case.append(&log[31..]);
        assert_eq!(case.look(), ready());
    }

    #[test]
    fn a_line_without_an_end_decides_at_the_second_look() {
        let mut first = case("ready", None);
        first.append(b"ready");
        assert!(matches!(first.look(), State::Waiting(_)));
        assert_eq!(first.look(), ready());

        let mut growing = case("done", Some("done with errors"));
        growing.append(b"done");
        assert!(matches!(growing.look(), State::Waiting(_)));
        growing.append(b" with errors\n");
        assert_eq!(growing.look(), State::Failed("done with errors".into()));

        let mut late = case("ready", None);
        late.append(b"ready");
        assert_eq!(late.watch.look(Duration::ZERO), ready());
    }

    #[test]
    fn a_file_that_is_written_anew_is_read_from_the_start() {
        let old = b"old run, nothing to see here, just some lines\n".repeat(4);
        // Shorter than before, longer than before, and of exactly the same length.
        let mut same_length = b"ready\n".to_vec();
        same_length.resize(old.len(), b'.');
        let longer = [b"ready\n".to_vec(), b"another line\n".repeat(40)].concat();
        for new in [b"ready\n".to_vec(), longer, same_length] {
            let mut case = case("ready", None);
            case.append(&old);
            assert!(matches!(case.look(), State::Waiting(_)));
            fs::write(&case.path, &new).unwrap();
            assert_eq!(case.look(), ready(), "{} bytes", new.len());
        }
    }

    #[test]
    fn a_file_that_is_deleted_and_created_again_is_read_from_the_start() {
        let mut case = case("ready", None);
        case.append(&utf16("old run\r\n", false));
        assert!(matches!(case.look(), State::Waiting(_)));
        fs::remove_file(&case.path).unwrap();
        assert!(matches!(case.look(), State::Waiting(_)));
        // The new file is plain text although the old one was UTF-16.
        case.append(b"a new and longer run\nready\n");
        assert_eq!(case.look(), ready());
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_is_tried_again() {
        use std::os::windows::fs::OpenOptionsExt;

        let mut case = case("ready", None);
        case.append(b"ready\n");
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&case.path)
            .unwrap();
        assert_eq!(
            case.look(),
            State::Waiting("my build.log is locked by another program".into())
        );
        drop(lock);
        assert_eq!(case.look(), ready());
    }
}
