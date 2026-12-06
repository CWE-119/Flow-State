//! Versioned text-transform ABI. Plugins cannot access network, files, environment, or the database.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};
const MAX_TEXT: usize = 2 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    pub api_version: u32,
    pub description: String,
    pub module: String,
    pub permissions: Vec<String>,
}
#[derive(Debug, Clone)]
pub struct Plugin {
    pub manifest: Manifest,
    pub path: PathBuf,
}
impl Plugin {
    pub fn load(path: &Path) -> Result<Self> {
        ensure!(
            std::fs::metadata(path)?.len() <= 32 * 1024,
            "Plugin manifest too large"
        );
        let manifest: Manifest = serde_json::from_slice(&std::fs::read(path)?)?;
        ensure!(manifest.api_version == 1, "Unsupported plugin API version");
        ensure!(
            !manifest.id.is_empty()
                && manifest.id.len() <= 100
                && manifest
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)),
            "Invalid plugin ID"
        );
        ensure!(
            !manifest.name.trim().is_empty() && manifest.name.len() <= 120,
            "Invalid plugin name"
        );
        ensure!(
            manifest.permissions == ["selected-text"],
            "Only selected-text permission is supported"
        );
        let result = Self {
            manifest,
            path: path.canonicalize()?,
        };
        result.module_path()?;
        Ok(result)
    }
    fn module_path(&self) -> Result<PathBuf> {
        let root = self.path.parent().context("Plugin has no directory")?;
        let path = root.join(&self.manifest.module).canonicalize()?;
        ensure!(
            path.starts_with(root),
            "Plugin module must be inside its directory"
        );
        ensure!(
            std::fs::metadata(&path)?.len() <= 2 * 1024 * 1024,
            "Plugin module exceeds 2 MiB"
        );
        Ok(path)
    }
    pub fn transform(&self, input: &str) -> Result<String> {
        ensure!(input.len() <= MAX_TEXT, "Selection exceeds 2 MiB");
        let bytes = std::fs::read(self.module_path()?)?;
        let wasm = wat::parse_bytes(&bytes)?;
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, &wasm[..])?;
        let limits = StoreLimitsBuilder::new()
            .memory_size(16 * 1024 * 1024)
            .memories(1)
            .tables(1)
            .table_elements(1024)
            .instances(1)
            .build();
        let mut store = Store::new(&engine, limits);
        store.limiter(|limits: &mut StoreLimits| limits);
        store.set_fuel(5_000_000)?;
        // An empty linker deliberately grants no WASI or host functions.
        let linker = Linker::<StoreLimits>::new(&engine);
        let instance = linker.instantiate(&mut store, &module)?.start(&mut store)?;
        let memory = instance
            .get_memory(&store, "memory")
            .context("Plugin must export memory")?;
        let alloc = instance.get_typed_func::<i32, i32>(&store, "alloc")?;
        let transform = instance.get_typed_func::<(i32, i32), i64>(&store, "transform")?;
        let ptr = alloc.call(&mut store, input.len() as i32)?;
        ensure!(ptr >= 0, "Plugin returned a negative input pointer");
        memory.write(&mut store, ptr as usize, input.as_bytes())?;
        let packed = transform.call(&mut store, (ptr, input.len() as i32))? as u64;
        let output_ptr = (packed >> 32) as usize;
        let length = (packed & 0xffff_ffff) as usize;
        ensure!(length <= MAX_TEXT, "Plugin output exceeds 2 MiB");
        let mut output = vec![0; length];
        memory.read(&store, output_ptr, &mut output)?;
        String::from_utf8(output).context("Plugin returned invalid UTF-8")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn plugin(wat: &str) -> (tempfile::TempDir, Plugin) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("plugin.wat"), wat).unwrap();
        let manifest = Manifest {
            id: "test".into(),
            name: "Test".into(),
            version: "1".into(),
            api_version: 1,
            description: String::new(),
            module: "plugin.wat".into(),
            permissions: vec!["selected-text".into()],
        };
        let path = dir.path().join("plugin.json");
        std::fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let p = Plugin::load(&path).unwrap();
        (dir, p)
    }
    #[test]
    fn transforms_text_without_host_access() {
        let (_dir, p) = plugin(
            "(module (memory (export \"memory\") 1) (func (export \"alloc\") (param i32) (result i32) i32.const 0) (func (export \"transform\") (param i32 i32) (result i64) local.get 1 i64.extend_i32_u))",
        );
        assert_eq!(p.transform("hello │ world").unwrap(), "hello │ world");
    }
    #[test]
    fn fuel_stops_infinite_plugins() {
        let (_dir, p) = plugin(
            "(module (memory (export \"memory\") 1) (func (export \"alloc\") (param i32) (result i32) i32.const 0) (func (export \"transform\") (param i32 i32) (result i64) (loop $x br $x) i64.const 0))",
        );
        assert!(p.transform("test").is_err());
    }
    #[test]
    fn denies_host_imports() {
        let (_dir, p) = plugin("(module (import \"wasi_snapshot_preview1\" \"fd_write\" (func)))");
        assert!(p.transform("test").is_err());
    }
}
