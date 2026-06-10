use std::fs::{self, File};
use std::io::{self, BufWriter, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// macOSのZipにありがちな、アーカイブに含めたくないシステムファイル
pub const EXCLUDED_NAMES: &[&str] = &[
    ".DS_Store",
    "__MACOSX",
    ".Spotlight-V100",
    ".Trashes",
    ".TemporaryItems",
    ".fseventsd",
];

pub fn is_excluded(file_name: &str) -> bool {
    // "._" 始まりはAppleDouble(リソースフォーク)ファイル
    EXCLUDED_NAMES.contains(&file_name) || file_name.starts_with("._")
}

pub fn path_is_excluded(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(os) => is_excluded(&os.to_string_lossy()),
        _ => false,
    })
}

/// エントリ名を取得する。dittoなどはUTF-8フラグを立てずにUTF-8名を格納するため、
/// 生バイト列がUTF-8として正しければそちらを優先する(CP437誤読による文字化け対策)。
pub fn entry_name(raw: &[u8], decoded: &str) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => decoded.to_string(),
    }
}

/// Zip Slip(../や絶対パスでアーカイブ外へ書き込む攻撃)を防ぎつつ相対パス化する
pub fn safe_relative_path(name: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for comp in Path::new(name).components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}

#[derive(Clone, Debug)]
pub struct CreateOptions {
    /// 圧縮レベル (0-9, 0=無圧縮)
    pub level: u8,
    /// .DS_Storeなどのシステムファイルも含める
    pub include_system: bool,
}

impl Default for CreateOptions {
    fn default() -> Self {
        Self {
            level: 6,
            include_system: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CreateSummary {
    pub files: u64,
    pub total_bytes: u64,
    pub archive_bytes: u64,
}

/// inputsをZipアーカイブにまとめる。進捗はprogressコールバックへ1行ずつ通知する。
pub fn create_zip(
    output: &Path,
    inputs: &[PathBuf],
    opts: &CreateOptions,
    progress: &mut dyn FnMut(String),
) -> Result<CreateSummary> {
    if output.symlink_metadata().is_ok() {
        bail!("出力先 {} は既に存在します", output.display());
    }
    let file = File::create(output)
        .with_context(|| format!("{} を作成できません", output.display()))?;
    // 走査中に出力ファイル自身を巻き込まないよう、実体パスを控えておく
    let output_canon = output.canonicalize()?;
    let mut zip = ZipWriter::new(BufWriter::new(file));

    let method = if opts.level == 0 {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    let base_opts = SimpleFileOptions::default()
        .compression_method(method)
        .compression_level((opts.level > 0).then_some(opts.level as i64));

    let mut summary = CreateSummary::default();

    for input in inputs {
        let canon = input
            .canonicalize()
            .with_context(|| format!("{} が見つかりません", input.display()))?;
        let base = canon.parent().unwrap_or_else(|| Path::new("/"));

        let mut walker = WalkDir::new(&canon)
            .follow_links(false)
            .sort_by_file_name()
            .into_iter();
        while let Some(entry) = walker.next() {
            let entry = entry?;
            let path = entry.path();
            if path == output_canon {
                continue;
            }
            let file_name = entry.file_name().to_string_lossy();
            if !opts.include_system && is_excluded(&file_name) {
                if entry.file_type().is_dir() {
                    walker.skip_current_dir();
                }
                continue;
            }
            let name = path.strip_prefix(base)?.to_string_lossy().into_owned();

            if entry.file_type().is_symlink() {
                let target = fs::read_link(path)?;
                zip.add_symlink(&name, target.to_string_lossy(), base_opts)?;
                progress(format!("リンク追加: {name} -> {}", target.display()));
            } else if entry.file_type().is_dir() {
                let mode = entry.metadata()?.permissions().mode() & 0o7777;
                zip.add_directory(&name, base_opts.unix_permissions(mode))?;
            } else {
                let meta = entry.metadata()?;
                let mode = meta.permissions().mode() & 0o7777;
                let file_opts = base_opts
                    .unix_permissions(mode)
                    .large_file(meta.len() >= u32::MAX as u64);
                zip.start_file(&name, file_opts)?;
                let mut src = File::open(path)
                    .with_context(|| format!("{} を読み込めません", path.display()))?;
                let written = io::copy(&mut src, &mut zip)?;
                summary.files += 1;
                summary.total_bytes += written;
                progress(format!("追加: {name} ({})", human_size(written)));
            }
        }
    }

    let mut inner = zip.finish()?;
    inner.flush()?;
    summary.archive_bytes = inner.stream_position()?;
    Ok(summary)
}
