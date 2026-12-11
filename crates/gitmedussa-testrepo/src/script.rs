//! Stub.
use std::path::Path;

use crate::Error;

pub struct Script;
pub struct ScriptCommit;
pub struct Built {
    pub ids: Vec<String>,
}
impl Script {
    pub fn new() -> Script {
        Script
    }
    pub fn add(&mut self, _c: ScriptCommit) -> usize {
        0
    }
    pub fn build(&self, _git: &Path, _dir: &Path) -> Result<Built, Error> {
        Err(Error::BadOptions("not built".into()))
    }
}
impl ScriptCommit {
    pub fn new(_m: &str) -> ScriptCommit {
        ScriptCommit
    }
    pub fn write(self, _p: impl AsRef<[u8]>, _t: &str) -> ScriptCommit {
        self
    }
    pub fn delete(self, _p: impl AsRef<[u8]>) -> ScriptCommit {
        self
    }
    pub fn rename(self, _a: impl AsRef<[u8]>, _b: impl AsRef<[u8]>) -> ScriptCommit {
        self
    }
    pub fn branch(self, _b: &str) -> ScriptCommit {
        self
    }
    pub fn parents(self, _p: &[usize]) -> ScriptCommit {
        self
    }
}
