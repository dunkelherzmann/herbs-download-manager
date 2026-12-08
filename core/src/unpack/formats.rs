//! Each format's reader, handing every entry to the sink (SPECIFICATION.md §20): ZIP, 7z and tar with its pure-Rust
//! decompressors (docs/torrents-and-archives.md).

use std::borrow::Cow;
use std::io::{Read, Seek};

use super::safety::Sink;
use super::{Compression, Failure};

pub fn zip<R: Read + Seek>(src: R, password: Option<&str>, sink: &mut Sink) -> Result<(), Failure> {
    let mut archive = zip::ZipArchive::new(src).map_err(zip_failure)?;
    for i in 0..archive.len() {
        let mut file = match password {
            Some(p) => archive.by_index_decrypt(i, p.as_bytes()),
            None => archive.by_index(i),
        }
        .map_err(zip_failure)?;
        let name = file.name().map_err(zip_failure)?.into_owned();
        if file.is_dir() {
            sink.folder(&name)?;
        } else if file.is_symlink() {
            sink.skip(&name)?;
        } else if matches!(file.compression(), zip::CompressionMethod::Unsupported(_)) {
            // Its reader would only fail on the first read, which reads as damage.
            return Err(Failure::Unsupported);
        } else {
            let exec = file.unix_mode().is_some_and(|m| m & 0o111 != 0);
            sink.file(&name, &mut file, exec)?;
        }
    }
    Ok(())
}

fn zip_failure(e: zip::result::ZipError) -> Failure {
    use zip::result::ZipError;
    match e {
        ZipError::UnsupportedArchive(m) if m == ZipError::PASSWORD_REQUIRED => Failure::NeedsPassword,
        ZipError::InvalidPassword => Failure::WrongPassword,
        ZipError::UnsupportedArchive(_) | ZipError::CompressionMethodNotSupported(_) => Failure::Unsupported,
        _ => Failure::Damaged,
    }
}

/// Whether any entry of the ZIP is locked with a password.
pub fn zip_locked<R: Read + Seek>(src: R) -> bool {
    let Ok(mut archive) = zip::ZipArchive::new(src) else { return false };
    (0..archive.len()).any(|i| archive.by_index_raw(i).is_ok_and(|f| f.encrypted()))
}

pub fn seven<R: Read + Seek>(src: R, password: Option<&str>, sink: &mut Sink) -> Result<(), Failure> {
    let password = password.map(sevenz_rust2::Password::from).unwrap_or_default();
    let mut reader = sevenz_rust2::ArchiveReader::new(src, password).map_err(seven_failure)?;
    let mut stopped = None;
    let done = reader.for_each_entries(|entry, data| {
        let name = entry.name();
        let a = if entry.has_windows_attributes { entry.windows_attributes } else { 0 };
        // Bit 0x8000: Unix's mode is kept in the top 16 bits, as p7zip and 7-Zip on Linux write it.
        let mode = if a & 0x8000 != 0 { a >> 16 } else { 0 };
        let link = a & 0x400 != 0 || mode & 0o170000 == 0o120000;
        let result = if entry.is_anti_item {
            Ok(())
        } else if entry.is_directory() {
            sink.folder(name)
        } else if link {
            sink.skip(name)
        } else {
            sink.file(name, data, mode & 0o111 != 0)
        };
        result.map(|()| true).map_err(|f| {
            stopped = Some(f);
            sevenz_rust2::Error::Other(Cow::Borrowed("stopped"))
        })
    });
    if let Some(f) = stopped {
        return Err(f);
    }
    done.map_err(seven_failure)
}

fn seven_failure(e: sevenz_rust2::Error) -> Failure {
    use sevenz_rust2::Error;
    match e {
        Error::PasswordRequired => Failure::NeedsPassword,
        Error::UnsupportedCompressionMethod(_) | Error::Unsupported(_) | Error::UnsupportedVersion { .. } | Error::ExternalUnsupported => {
            Failure::Unsupported
        }
        _ => Failure::Damaged,
    }
}

/// Whether the 7z needs a password: its list of names is locked, or its first file is.
pub fn seven_locked<R: Read + Seek>(src: R) -> bool {
    use sevenz_rust2::{EntryDecision, Error, Password};
    let mut reader = match sevenz_rust2::ArchiveReader::new(src, Password::empty()) {
        Ok(r) => r,
        Err(e) => return matches!(e, Error::PasswordRequired),
    };
    let mut locked = false;
    let done = reader.for_each_entries_with_decision(|entry, data| {
        if !entry.has_stream {
            return Ok(EntryDecision::Continue);
        }
        let mut one = [0u8; 1];
        if let Err(e) = data.read(&mut one) {
            locked = e.to_string().contains("assword");
        }
        Ok(EntryDecision::Stop)
    });
    locked || matches!(done, Err(Error::PasswordRequired))
}

pub fn tar<R: Read>(src: R, compression: Compression, sink: &mut Sink) -> Result<(), Failure> {
    let data: Box<dyn Read> = match compression {
        Compression::None => Box::new(src),
        Compression::Gz => Box::new(flate2::read::MultiGzDecoder::new(src)),
        Compression::Bz2 => Box::new(bzip2::read::MultiBzDecoder::new(src)),
        Compression::Xz => Box::new(lzma_rust2::XzReader::new(src, true)),
        Compression::Zst => Box::new(ruzstd::decoding::StreamingDecoder::new(src).map_err(|_| Failure::Damaged)?),
    };
    let mut archive = tar::Archive::new(data);
    for entry in archive.entries().map_err(|_| Failure::Damaged)? {
        let mut entry = entry.map_err(|_| Failure::Damaged)?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                let exec = entry.header().mode().is_ok_and(|m| m & 0o111 != 0);
                sink.file(&name, &mut entry, exec)?;
            }
            tar::EntryType::Directory => sink.folder(&name)?,
            _ => sink.skip(&name)?,
        }
    }
    Ok(())
}
