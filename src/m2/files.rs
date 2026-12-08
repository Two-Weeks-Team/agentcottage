use super::Failure;
use agent_collaboration_baseline::M2Anchor;
use ed25519_dalek::SigningKey;
use rustix::fs::{self, AtFlags, Mode, OFlags};
use serde::de::DeserializeOwned;
use std::{
    fs::File,
    io::{self, Read, Write},
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

const MAX_INPUT: u64 = 4 * 1024 * 1024;

pub(super) fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    let file = fs::open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| Failure::Input("cannot open input file"))?;
    let file = File::from(file);
    if !file
        .metadata()
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_INPUT)
    {
        return Err(Failure::Input("input must be a bounded regular file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_INPUT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Failure::Input("cannot read input file"))?;
    if bytes.len() as u64 > MAX_INPUT {
        return Err(Failure::Input("input exceeds size limit"));
    }
    Ok(bytes)
}

pub(super) fn json<T: DeserializeOwned>(path: &Path) -> Result<T, Failure> {
    serde_json::from_slice(&read(path)?).map_err(|_| Failure::Input("invalid input JSON"))
}

pub(super) fn pin(path: &Path) -> Result<[u8; 32], Failure> {
    let bytes = read(path)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| Failure::Input("invalid public pin"))?
        .trim();
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Failure::Input("invalid public pin"));
    }
    let mut pin = [0; 32];
    for (byte, hex) in pin.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        let pair = std::str::from_utf8(hex).map_err(|_| Failure::Input("invalid public pin"))?;
        *byte = u8::from_str_radix(pair, 16).map_err(|_| Failure::Input("invalid public pin"))?;
    }
    Ok(pin)
}

/// Open from a directory descriptor at every path component. Git worktrees use a
/// marker file and ordinary checkouts use a marker directory, so reject either.
pub(super) fn key(path: &Path, scope: &M2Anchor) -> Result<SigningKey, Failure> {
    read_key(path, scope).map_err(|_| {
        Failure::Input(
            "role key must be a regular 0600 file owned by the effective user outside a repository in a 0700 directory",
        )
    })
}

fn read_key(path: &Path, scope: &M2Anchor) -> io::Result<SigningKey> {
    let path = std::path::absolute(path)?;
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    if path.starts_with(&scope.checkout.canonical_worktree) {
        return Err(denied());
    }
    let parent = path.parent().ok_or_else(denied)?;
    let name = path.file_name().ok_or_else(denied)?;
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory = fs::open("/", flags, Mode::empty()).map_err(io::Error::from)?;
    for part in parent.components() {
        match part {
            Component::RootDir => {}
            Component::Normal(name) => {
                directory =
                    fs::openat(&directory, name, flags, Mode::empty()).map_err(io::Error::from)?;
            }
            _ => return Err(denied()),
        }
        if entry_exists(&directory, ".git")?
            || (entry_exists(&directory, "HEAD")?
                && entry_exists(&directory, "objects")?
                && entry_exists(&directory, "refs")?)
        {
            return Err(denied());
        }
    }
    let directory = File::from(directory);
    if directory.metadata()?.mode() & 0o7777 != 0o700 {
        return Err(denied());
    }
    let file = fs::openat(
        &directory,
        name,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(io::Error::from)?;
    let mut file = File::from(file);
    if !valid_key_metadata(&file.metadata()?, rustix::process::geteuid().as_raw()) {
        return Err(denied());
    }
    let mut seed = Zeroizing::new([0; 32]);
    file.read_exact(&mut *seed)?;
    if file.read(&mut [0])? != 0 {
        return Err(denied());
    }
    Ok(SigningKey::from_bytes(&seed))
}

fn valid_key_metadata(metadata: &std::fs::Metadata, owner: u32) -> bool {
    metadata.is_file()
        && metadata.mode() & 0o7777 == 0o600
        && metadata.len() == 32
        && metadata.nlink() == 1
        && metadata.uid() == owner
}

fn entry_exists(directory: &impl rustix::fd::AsFd, name: &str) -> io::Result<bool> {
    match fs::statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(rustix::io::Errno::NOENT) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub(super) struct Output {
    destination: PathBuf,
    parent: File,
    temporary: NamedTempFile,
}

impl Output {
    pub fn reserve(path: &Path) -> Result<Self, Failure> {
        let destination =
            std::path::absolute(path).map_err(|_| Failure::Input("invalid output path"))?;
        if destination.file_name().is_none() {
            return Err(Failure::Input("output must name a file"));
        }
        if !matches!(destination.symlink_metadata(), Err(ref e) if e.kind() == io::ErrorKind::NotFound)
        {
            return Err(Failure::Procedure("cannot reserve a new output file"));
        }
        let directory = destination
            .parent()
            .ok_or(Failure::Input("invalid output directory"))?;
        let parent = File::open(directory)
            .map_err(|_| Failure::Procedure("cannot open output directory"))?;
        let temporary = NamedTempFile::new_in(directory)
            .map_err(|_| Failure::Procedure("cannot reserve a new output file"))?;
        Ok(Self {
            destination,
            parent,
            temporary,
        })
    }

    pub fn write(mut self, bytes: &[u8]) -> Result<(), Failure> {
        self.temporary
            .write_all(bytes)
            .and_then(|()| self.temporary.as_file().sync_all())
            .map_err(|_| Failure::Procedure("cannot write result file"))?;
        self.temporary
            .persist_noclobber(&self.destination)
            .map_err(|_| Failure::Procedure("cannot publish result file"))?;
        self.parent
            .sync_all()
            .map_err(|_| Failure::Procedure("cannot sync output directory"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn role_key_requires_the_effective_uid() {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(&[0; 32]).unwrap();
        file.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .unwrap();
        let metadata = file.as_file().metadata().unwrap();
        let uid = rustix::process::geteuid().as_raw();
        assert!(valid_key_metadata(&metadata, uid));
        assert!(!valid_key_metadata(&metadata, uid ^ 1));
    }
}
