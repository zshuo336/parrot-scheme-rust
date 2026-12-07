use alloc::{boxed::Box, collections::BTreeMap, string::String, sync::Arc, vec::Vec};
use parrot_scheme_rust::{
    FileError, FileErrorKind, FileHandle, FileOptions, FileResult, FileSystem,
};
use spin::Mutex;

type Contents = Arc<Mutex<Vec<u8>>>;

#[derive(Default)]
pub(super) struct MemoryFiles {
    entries: Mutex<BTreeMap<String, Contents>>,
}

fn error(kind: FileErrorKind) -> FileError {
    FileError {
        kind,
        message: "MCU memory file".into(),
    }
}

impl FileSystem for MemoryFiles {
    fn open(&self, path: &str, options: FileOptions) -> FileResult<Box<dyn FileHandle>> {
        let mut entries = self.entries.lock();
        if path
            .match_indices('/')
            .any(|(i, _)| entries.contains_key(&path[..i]))
        {
            return Err(error(FileErrorKind::NotFound));
        }
        if path.is_empty() || path.ends_with('/') {
            return Err(error(FileErrorKind::NotFound));
        }
        let data = match entries.get(path) {
            Some(_) if options.output && !options.no_create && !options.no_fail => {
                return Err(error(FileErrorKind::AlreadyExists));
            }
            Some(data) => data.clone(),
            None if !options.output || options.no_create => {
                return Err(error(FileErrorKind::NotFound));
            }
            None => {
                let data = Contents::default();
                entries.insert(path.into(), data.clone());
                data
            }
        };
        if options.output && !options.no_truncate {
            data.lock().clear();
        }
        Ok(Box::new(Handle {
            data,
            position: 0,
            options,
        }))
    }
    fn exists(&self, path: &str) -> FileResult<bool> {
        Ok(self.entries.lock().contains_key(path))
    }
    fn delete(&self, path: &str) -> FileResult<()> {
        self.entries
            .lock()
            .remove(path)
            .map(|_| ())
            .ok_or_else(|| error(FileErrorKind::NotFound))
    }
}

struct Handle {
    data: Contents,
    position: usize,
    options: FileOptions,
}

impl FileHandle for Handle {
    fn read(&mut self, target: &mut [u8]) -> FileResult<usize> {
        if !self.options.input {
            return Err(error(FileErrorKind::Read));
        }
        let data = self.data.lock();
        let remaining = data.get(self.position..).unwrap_or_default();
        let n = remaining.len().min(target.len());
        target[..n].copy_from_slice(&remaining[..n]);
        self.position += n;
        Ok(n)
    }
    fn write(&mut self, source: &[u8]) -> FileResult<usize> {
        if !self.options.output {
            return Err(error(FileErrorKind::Write));
        }
        if source.is_empty() {
            return Ok(0);
        }
        let end = self
            .position
            .checked_add(source.len())
            .ok_or_else(|| error(FileErrorKind::Write))?;
        let mut data = self.data.lock();
        let extra = end.saturating_sub(data.len());
        if extra > 0 {
            data.try_reserve_exact(extra)
                .map_err(|_| error(FileErrorKind::Write))?;
            data.resize(end, 0);
        }
        data[self.position..end].copy_from_slice(source);
        self.position = end;
        Ok(source.len())
    }
    fn position(&mut self) -> FileResult<u64> {
        Ok(self.position as u64)
    }
    fn seek(&mut self, position: u64) -> FileResult<()> {
        self.position = usize::try_from(position).map_err(|_| error(FileErrorKind::Filename))?;
        Ok(())
    }
}
