//! One file.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flate2::read::DeflateDecoder;
use sha2::{Digest, Sha256};

use super::checked::Checked;
use super::{Carrier, FetchError, PinnedFile, host_of};

/// How often somebody is told how far it is.
const TELL: Duration = Duration::from_millis(200);
/// How often to go on after the connection has broken in the middle.
const ATTEMPTS: u32 = 5;

/// How long to leave a busy host alone, if it does not say so itself.
const WAITS: [Duration; 4] =
    [Duration::from_secs(2), Duration::from_secs(10), Duration::from_secs(30), Duration::from_secs(60)];
/// Nobody should have to wait longer without a word.
const LONGEST_WAIT: Duration = Duration::from_secs(120);

/// Brings a file into the folder, unless the right one is there. `progress` is told how many bytes there are
/// and says whether to go on. What has come already is kept beside its place, with a part of its sum and
/// `.part` behind the name, so that nobody goes on with the file of another version.
pub fn fetch(
    carrier: &dyn Carrier,
    file: &PinnedFile,
    folder: &Path,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(), FetchError> {
    let place = folder.join(&file.place);
    if is_right(file, &place) {
        Checked::add(folder, file)?;
        return if progress(file.bytes) { Ok(()) } else { Err(FetchError::Stopped) };
    }
    if let Some(parent) = place.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = beside(&place, &format!("{}.part", file.sha256.get(..8).unwrap_or_default()));
    let mut attempts = 0;
    let mut waits = WAITS.into_iter();
    loop {
        match go_on(carrier, file, &part, progress) {
            Ok(()) => break,
            Err(FetchError::Busy { host, wait }) => {
                let Some(usual) = waits.next() else { return Err(FetchError::Busy { host, wait }) };
                let wait = wait.unwrap_or(usual);
                if wait > LONGEST_WAIT {
                    return Err(FetchError::Busy { host, wait: Some(wait) });
                }
                carrier.wait(wait);
            }
            // As long as something comes, it is worth going on.
            Err(FetchError::Unreachable { .. }) if attempts < ATTEMPTS && length(&part) > 0 => attempts += 1,
            Err(error) => return Err(error),
        }
    }
    let unpacked = beside(&place, "new");
    let ready = match check(file, &part, &unpacked) {
        Ok(ready) => ready,
        Err(error) => {
            if file.packed_at.is_some() {
                fs::remove_file(&unpacked)?;
            }
            // If only the disk is full, what has come is as good as before.
            if matches!(error, FetchError::Wrong(_)) {
                fs::remove_file(&part)?;
            }
            return Err(error);
        }
    };
    fs::rename(&ready, &place)?;
    if ready != part {
        fs::remove_file(&part)?;
    }
    Checked::add(folder, file)?;
    Ok(())
}

/// Whether that file is there and is the one that was ordered. All of it is read.
pub fn is_right(file: &PinnedFile, place: &Path) -> bool {
    File::open(place).and_then(|there| sum_of(&mut BufReader::new(there))).is_ok_and(|sum| sum == file.sha256)
}

/// Fetches what is missing.
fn go_on(
    carrier: &dyn Carrier,
    file: &PinnedFile,
    part: &Path,
    progress: &mut dyn FnMut(u64) -> bool,
) -> Result<(), FetchError> {
    let begins = file.packed_at.unwrap_or(0);
    let mut here = length(part).min(file.bytes);
    if !progress(here) {
        return Err(FetchError::Stopped);
    }
    if here == file.bytes {
        return Ok(());
    }
    let (mut source, from) = carrier.bring(&file.address, begins + here, file.bytes - here)?;
    let mut target = OpenOptions::new().create(true).write(true).truncate(false).open(part)?;
    let broken = |why: &io::Error| FetchError::Unreachable {
        host: host_of(&file.address).to_owned(),
        why: why.to_string(),
    };
    if from != begins + here {
        // The host sends all of it. What is before our place is passed over, and we begin again.
        here = 0;
        let passed = io::copy(&mut source.by_ref().take(begins), &mut io::sink());
        passed.map_err(|error| broken(&error))?;
    }
    target.set_len(here)?;
    target.seek(SeekFrom::Start(here))?;
    let mut source = source.take(file.bytes - here);
    let (mut buffer, mut told) = (vec![0; 64 * 1024], Instant::now());
    loop {
        let count = source.read(&mut buffer).map_err(|error| broken(&error))?;
        if count == 0 {
            break;
        }
        target.write_all(&buffer[..count])?;
        here += count as u64;
        if told.elapsed() >= TELL {
            told = Instant::now();
            if !progress(here) {
                return Err(FetchError::Stopped);
            }
        }
    }
    target.sync_all()?;
    if here < file.bytes {
        return Err(broken(&io::Error::other("the connection broke off")));
    }
    Ok(())
}

/// Unpacks the file if it is packed, and returns where it lies if it is the right one.
fn check(file: &PinnedFile, part: &Path, unpacked: &Path) -> Result<PathBuf, FetchError> {
    let mut source = BufReader::new(File::open(part)?);
    let (place, sum) = if file.packed_at.is_some() {
        let mut target = Summing { sum: Sha256::new(), target: File::create(unpacked)?, is_full: false };
        let result = io::copy(&mut DeflateDecoder::new(source), &mut target);
        match result {
            Err(error) if target.is_full => return Err(error.into()),
            // Bytes that make no sense are not worth a sentence of their own: it is the wrong file.
            Err(_) => (unpacked, None),
            Ok(_) => {
                target.target.sync_all()?;
                (unpacked, Some(in_hexadecimal(&target.sum.finalize())))
            }
        }
    } else {
        (part, Some(sum_of(&mut source)?))
    };
    if sum.is_some_and(|sum| sum == file.sha256) {
        return Ok(place.to_owned());
    }
    Err(FetchError::Wrong(host_of(&file.address).to_owned()))
}

fn sum_of(source: &mut impl Read) -> io::Result<String> {
    let mut summing = Summing { sum: Sha256::new(), target: io::sink(), is_full: false };
    io::copy(source, &mut summing)?;
    Ok(in_hexadecimal(&summing.sum.finalize()))
}

pub fn in_hexadecimal(bytes: &[u8]) -> String {
    let digit = |half: u8| char::from_digit(half.into(), 16).unwrap_or('?');
    bytes.iter().flat_map(|byte| [digit(byte >> 4), digit(byte & 15)]).collect()
}

/// Passes on what is written, and adds it up.
struct Summing<W> {
    sum: Sha256,
    target: W,
    /// The target did not take it, so an error is not the fault of what was read.
    is_full: bool,
}

impl<W: Write> Write for Summing<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.target.write(bytes).inspect_err(|_| self.is_full = true)?;
        self.sum.update(&bytes[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}

fn length(file: &Path) -> u64 {
    fs::metadata(file).map_or(0, |about| about.len())
}

/// The same name with something behind it.
fn beside(place: &Path, ending: &str) -> PathBuf {
    let mut name = place.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(ending);
    place.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use flate2::Compression;
    use flate2::write::DeflateEncoder;

    use super::*;

    const SUM_OF_HELLO: &str = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";

    /// An internet with one file, whose connections break after so many bytes each.
    struct Wire {
        /// So often it says first that it is busy.
        busy: Mutex<usize>,
        file: Vec<u8>,
        breaks_after: Mutex<Vec<usize>>,
        sends_parts: bool,
        asked: Mutex<Vec<(u64, u64)>>,
    }

    impl Wire {
        fn with(file: &[u8]) -> Self {
            let busy = Mutex::default();
            Self {
                busy,
                file: file.to_vec(),
                breaks_after: Mutex::default(),
                sends_parts: true,
                asked: Mutex::default(),
            }
        }
    }

    impl Carrier for Wire {
        fn bring(&self, _: &str, from: u64, count: u64) -> Result<(Box<dyn Read>, u64), FetchError> {
            self.asked.lock().unwrap().push((from, count));
            let mut busy = self.busy.lock().unwrap();
            if *busy > 0 {
                *busy -= 1;
                return Err(FetchError::Busy { host: "example".into(), wait: None });
            }
            let from = if self.sends_parts { from } else { 0 };
            let mut rest = self.file[from as usize..].to_vec();
            if let Some(count) = self.breaks_after.lock().unwrap().pop() {
                rest.truncate(count);
            }
            Ok((Box::new(io::Cursor::new(rest)), from))
        }

        fn wait(&self, _: Duration) {}
    }

    fn hello() -> PinnedFile {
        PinnedFile {
            address: "https://example/hello".into(),
            place: "sub/hello.txt".into(),
            bytes: 5,
            sha256: SUM_OF_HELLO.into(),
            packed_at: None,
        }
    }

    fn bring(wire: &Wire, file: &PinnedFile, folder: &Path) -> Result<(), FetchError> {
        fetch(wire, file, folder, &mut |_| true)
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let names = fs::read_dir(folder.join("sub")).unwrap();
        names.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect()
    }

    #[test]
    fn a_file_comes_and_is_not_fetched_twice() {
        let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(b"hello"));
        bring(&wire, &hello(), home.path()).unwrap();
        bring(&wire, &hello(), home.path()).unwrap();
        assert_eq!(fs::read(home.path().join("sub/hello.txt")).unwrap(), b"hello");
        assert_eq!(files_in(home.path()), ["hello.txt"]);
        assert_eq!(wire.asked.lock().unwrap().len(), 1);
    }

    #[test]
    fn it_goes_on_where_the_connection_broke() {
        let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(b"hello"));
        *wire.breaks_after.lock().unwrap() = vec![1, 2];
        bring(&wire, &hello(), home.path()).unwrap();
        assert_eq!(*wire.asked.lock().unwrap(), [(0, 5), (2, 3), (3, 2)]);
    }

    #[test]
    fn a_host_that_sends_no_parts_does_no_harm() {
        let home = tempfile::tempdir().unwrap();
        let wire = Wire { sends_parts: false, ..Wire::with(b"hello") };
        *wire.breaks_after.lock().unwrap() = vec![3];
        bring(&wire, &hello(), home.path()).unwrap();
        assert_eq!(fs::read(home.path().join("sub/hello.txt")).unwrap(), b"hello");
    }

    #[test]
    fn a_busy_host_is_asked_again_but_not_for_ever() {
        for (busy, comes) in [(3, true), (30, false)] {
            let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(b"hello"));
            *wire.busy.lock().unwrap() = busy;
            assert_eq!(bring(&wire, &hello(), home.path()).is_ok(), comes);
        }
    }

    #[test]
    fn a_wrong_file_never_gets_its_name() {
        let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(b"jello"));
        assert!(matches!(bring(&wire, &hello(), home.path()), Err(FetchError::Wrong(_))));
        assert_eq!(files_in(home.path()), [""; 0], "nothing is left that would be wrong the next time");
    }

    #[test]
    fn whoever_stops_can_go_on_later() {
        let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(b"hello"));
        *wire.breaks_after.lock().unwrap() = vec![2];
        let mut calls = 0;
        let stopped = fetch(&wire, &hello(), home.path(), &mut |_| {
            calls += 1;
            calls < 2
        });
        assert!(matches!(stopped, Err(FetchError::Stopped)));
        assert_eq!(files_in(home.path()), ["hello.txt.2cf24dba.part"]);
        bring(&wire, &hello(), home.path()).unwrap();
        assert_eq!(wire.asked.lock().unwrap().last(), Some(&(2, 3)));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_full_disk_costs_nothing_that_has_come() {
        let packed = packed_hello();
        let file = PinnedFile { bytes: packed.len() as u64, packed_at: Some(0), ..hello() };
        let (home, wire) = (tempfile::tempdir().unwrap(), Wire::with(&packed));
        fs::create_dir(home.path().join("sub")).unwrap();
        std::os::unix::fs::symlink("/dev/full", home.path().join("sub/hello.txt.new")).unwrap();
        assert!(matches!(bring(&wire, &file, home.path()), Err(FetchError::Disk(_))));
        assert_eq!(files_in(home.path()), ["hello.txt.2cf24dba.part"]);
        bring(&wire, &file, home.path()).unwrap();
        assert_eq!(wire.asked.lock().unwrap().len(), 1);
    }

    fn packed_hello() -> Vec<u8> {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(b"hello").unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn a_file_inside_a_larger_one_is_unpacked() {
        let packed = packed_hello();
        let larger = [b"in front", &packed[..], b"behind"].concat();
        let file = PinnedFile { bytes: packed.len() as u64, packed_at: Some(8), ..hello() };
        for sends_parts in [true, false] {
            let home = tempfile::tempdir().unwrap();
            let wire = Wire { sends_parts, ..Wire::with(&larger) };
            bring(&wire, &file, home.path()).unwrap();
            assert_eq!(fs::read(home.path().join("sub/hello.txt")).unwrap(), b"hello");
            assert_eq!(files_in(home.path()), ["hello.txt"]);
        }
        let wire = Wire::with(b"in front, and then nothing that could be unpacked");
        let home = tempfile::tempdir().unwrap();
        assert!(matches!(bring(&wire, &file, home.path()), Err(FetchError::Wrong(_))));
    }
}
