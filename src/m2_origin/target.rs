use super::{M2ObservedCheckout, VerifiedM2Anchor};
use crate::{Error, sha256};
use rustix::fs::{self, Mode, OFlags};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Component,
    process::Command,
};

const README: &str = "README.md";
const MAX_README_BYTES: u64 = 4 * 1024 * 1024;

pub(super) struct Checkout {
    directory: File,
}

pub(super) struct StagedReadme<'a> {
    checkout: &'a Checkout,
    name: &'a str,
    identity: [u8; 16],
    committed: bool,
}

impl StagedReadme<'_> {
    pub fn identity(&self) -> [u8; 16] {
        self.identity
    }

    pub fn retain(mut self) {
        self.committed = true;
    }
}

impl Drop for StagedReadme<'_> {
    fn drop(&mut self) {
        if !self.committed && self.checkout.staged_identity(self.name).ok() == Some(self.identity) {
            let _ = self.checkout.remove_stage(self.name);
        }
    }
}

pub(super) struct Readme {
    pub bytes: Vec<u8>,
    pub identity: [u8; 16],
    permissions: std::fs::Permissions,
}

impl Checkout {
    pub fn open(anchor: &VerifiedM2Anchor) -> Result<Self, Error> {
        let expected = &anchor.scope.checkout;
        let path = &expected.canonical_worktree;
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mut directory = fs::open("/", flags, Mode::empty()).map_err(std::io::Error::from)?;
        for component in path.components() {
            if let Component::Normal(name) = component {
                directory = fs::openat(&directory, name, flags, Mode::empty())
                    .map_err(std::io::Error::from)?;
            }
        }
        let mut git = Command::new("git");
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        let observed = git
            .current_dir(path)
            .args([
                "--no-optional-locks",
                "rev-parse",
                "--show-toplevel",
                "HEAD",
            ])
            .output()?;
        let mut lines = std::str::from_utf8(&observed.stdout)
            .map_err(|_| Error::M2TargetMismatch)?
            .lines();
        if !observed.status.success()
            || lines.next().map(std::path::Path::new) != Some(path.as_path())
            || lines.next() != Some(&expected.baseline_head)
            || lines.next().is_some()
            || path.canonicalize().ok().as_ref() != Some(path)
        {
            return Err(Error::M2TargetMismatch);
        }
        let directory = File::from(directory);
        if identity(&directory)? != identity(&File::open(path)?)? {
            return Err(Error::M2TargetMismatch);
        }
        Ok(Self { directory })
    }

    fn open_file(&self, name: &str) -> Result<File, Error> {
        let file = fs::openat(
            &self.directory,
            name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        let file = File::from(file);
        if !file.metadata()?.is_file() {
            return Err(Error::M2TargetMismatch);
        }
        Ok(file)
    }

    pub fn read(&self) -> Result<Readme, Error> {
        self.read_named(README)
    }

    pub fn read_named(&self, name: &str) -> Result<Readme, Error> {
        let file = self.open_file(name)?;
        let identity = identity(&file)?;
        let permissions = file.metadata()?.permissions();
        let mut bytes = Vec::new();
        file.take(MAX_README_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_README_BYTES {
            return Err(Error::M2TargetMismatch);
        }
        Ok(Readme {
            bytes,
            identity,
            permissions,
        })
    }

    pub fn observe(&self, anchor: &VerifiedM2Anchor) -> Result<M2ObservedCheckout, Error> {
        Ok(M2ObservedCheckout {
            canonical_worktree: anchor.scope.checkout.canonical_worktree.clone(),
            baseline_head: anchor.scope.checkout.baseline_head.clone(),
            digest: sha256(&self.read()?.bytes),
        })
    }

    pub fn stage<'a>(
        &'a self,
        name: &'a str,
        original: &Readme,
        append: &[u8],
    ) -> Result<StagedReadme<'a>, Error> {
        if original.bytes.len().saturating_add(append.len()) as u64 > MAX_README_BYTES {
            return Err(Error::M2TargetMismatch);
        }
        let file = fs::openat(
            &self.directory,
            name,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(std::io::Error::from)?;
        let mut file = File::from(file);
        let stage = StagedReadme {
            checkout: self,
            name,
            identity: identity(&file)?,
            committed: false,
        };
        file.write_all(&original.bytes)?;
        file.write_all(append)?;
        file.set_permissions(original.permissions.clone())?;
        file.sync_all()?;
        self.sync()?;
        Ok(stage)
    }

    pub fn staged_identity(&self, name: &str) -> Result<[u8; 16], Error> {
        identity(&self.open_file(name)?)
    }

    pub fn install(&self, name: &str) -> Result<(), Error> {
        fs::renameat(&self.directory, name, &self.directory, README)
            .map_err(std::io::Error::from)?;
        self.sync()
    }

    pub fn sync(&self) -> Result<(), Error> {
        self.directory.sync_all()?;
        Ok(())
    }

    pub fn remove_stage(&self, name: &str) -> Result<(), Error> {
        fs::unlinkat(&self.directory, name, fs::AtFlags::empty()).map_err(std::io::Error::from)?;
        self.sync()
    }
}

fn identity(file: &File) -> Result<[u8; 16], Error> {
    let metadata = file.metadata()?;
    let mut identity = [0; 16];
    identity[..8].copy_from_slice(&metadata.dev().to_be_bytes());
    identity[8..].copy_from_slice(&metadata.ino().to_be_bytes());
    Ok(identity)
}
