use std::path::PathBuf;
use std::time::Duration;

use vello::wgpu::{Adapter, AdapterInfo, Device, Features, PipelineCache, PipelineCacheDescriptor};

/*
 * PrismShell (patch 64): the gpu's compiled pipelines are kept on disk between runs.
 * vello builds about sixty compute pipelines on the first frame, and without a cache
 * every start of the shell compiled them all again: that, not the cpu work of drawing
 * (a bar frame is 0.4 ms), is what the first second or two of a start went on.
 * The cache file is per gpu and driver (the driver rejects data made by another one,
 * and `fallback` then starts an empty cache), and is written once, a few seconds after
 * the start, when the pipelines it holds have been built
 */
const SAVE_AFTER: Duration = Duration::from_secs(8);

// the feature the device has to be opened with; none when the driver can't keep a cache
pub fn feature(adapter: &Adapter) -> Features {
    if adapter.features().contains(Features::PIPELINE_CACHE) {
        Features::PIPELINE_CACHE
    } else {
        Features::empty()
    }
}

// where this gpu's cache lives: ~/.cache/amane/pipelines-<hash of the gpu and its driver>.bin
fn path(info: &AdapterInfo) -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;

    // FNV-1a over what tells one gpu and driver from another
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;

    let key = format!(
        "{}|{}|{}|{:?}|{}|{}",
        info.name, info.vendor, info.device, info.backend, info.driver, info.driver_info
    );

    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }

    Some(base.join("amane").join(format!("pipelines-{hash:016x}.bin")))
}

// the cache for this device, filled from the file of the last run when there is one
pub fn open(device: &Device, adapter: &Adapter) -> Option<(PipelineCache, PathBuf)> {
    if !device.features().contains(Features::PIPELINE_CACHE) {
        return None;
    }

    let path = path(&adapter.get_info())?;
    let data = std::fs::read(&path).ok();

    let descriptor = PipelineCacheDescriptor {
        label: Some("amane pipelines"),
        data: data.as_deref(),
        fallback: true,
    };

    // the data is only ever what get_data returned on this same gpu and driver (the file is named by both)
    let cache = unsafe { device.create_pipeline_cache(&descriptor) };

    Some((cache, path))
}

// writes the cache once the first frames have built their pipelines; nothing is written when it has not grown
pub fn save_later(cache: PipelineCache, path: PathBuf) {
    let _ = std::thread::Builder::new().name(String::from("pipelines")).spawn(move || {
        std::thread::sleep(SAVE_AFTER);

        let Some(data) = cache.get_data() else {
            return;
        };

        if std::fs::metadata(&path).is_ok_and(|file| file.len() == data.len() as u64) {
            return;
        }

        let Some(dir) = path.parent() else {
            return;
        };

        let _ = std::fs::create_dir_all(dir);

        // a temporary file and a rename, so a shell that exits half-way never leaves a torn cache
        let temporary = path.with_extension("tmp");

        if std::fs::write(&temporary, &data).is_ok() {
            let _ = std::fs::rename(&temporary, &path);
        }
    });
}
