use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand};
use zip::ZipArchive;
use zips::{
    create_zip, entry_name, human_size, path_is_excluded, safe_relative_path, CreateOptions,
};

#[derive(Parser)]
#[command(name = "zips-cli", version, about = "macOS向けZipアーカイバー")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Zipアーカイブを作成する
    #[command(visible_alias = "c")]
    Create {
        /// 出力するZipファイル
        output: PathBuf,
        /// アーカイブに含めるファイル/ディレクトリ
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// 圧縮レベル (0-9, 0=無圧縮)
        #[arg(short, long, default_value_t = 6, value_parser = clap::value_parser!(u8).range(0..=9))]
        level: u8,
        /// .DS_StoreなどのmacOSシステムファイルも含める
        #[arg(long)]
        all: bool,
    },
    /// Zipアーカイブを展開する
    #[command(visible_alias = "x")]
    Extract {
        /// 展開するZipファイル
        archive: PathBuf,
        /// 展開先ディレクトリ
        #[arg(short, long, default_value = ".")]
        dest: PathBuf,
        /// 既存ファイルを上書きする
        #[arg(short = 'f', long)]
        overwrite: bool,
        /// __MACOSXや._*などのmacOSシステムファイルも展開する
        #[arg(long)]
        all: bool,
    },
    /// アーカイブの内容を一覧表示する
    #[command(visible_alias = "ls")]
    List {
        /// 表示するZipファイル
        archive: PathBuf,
    },
}

fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Commands::Create {
            output,
            inputs,
            level,
            all,
        } => cmd_create(&output, &inputs, level, all),
        Commands::Extract {
            archive,
            dest,
            overwrite,
            all,
        } => cmd_extract(&archive, &dest, overwrite, all),
        Commands::List { archive } => cmd_list(&archive),
    };
    if let Err(e) = result {
        eprintln!("エラー: {e:#}");
        std::process::exit(1);
    }
}

fn cmd_create(output: &Path, inputs: &[PathBuf], level: u8, all: bool) -> Result<()> {
    let opts = CreateOptions {
        level,
        include_system: all,
    };
    let summary = create_zip(output, inputs, &opts, &mut |msg| println!("  {msg}"))?;
    println!(
        "完了: {} ({}ファイル, {} -> {})",
        output.display(),
        summary.files,
        human_size(summary.total_bytes),
        human_size(summary.archive_bytes),
    );
    Ok(())
}

fn cmd_extract(archive: &Path, dest: &Path, overwrite: bool, all: bool) -> Result<()> {
    let file = File::open(archive)
        .with_context(|| format!("{} を開けません", archive.display()))?;
    let mut zip = ZipArchive::new(BufReader::new(file))
        .with_context(|| format!("{} はZipアーカイブとして読めません", archive.display()))?;
    fs::create_dir_all(dest)?;

    let mut files = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let name = entry_name(entry.name_raw(), entry.name());
        let Some(rel) = safe_relative_path(&name) else {
            eprintln!("  スキップ (不正なパス): {name}");
            continue;
        };
        if !all && path_is_excluded(&rel) {
            continue;
        }
        let out = dest.join(rel);

        if entry.is_dir() {
            fs::create_dir_all(&out)?;
            set_mode(&out, entry.unix_mode())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent)?;
        }
        if out.symlink_metadata().is_ok() {
            if !overwrite {
                bail!("{} は既に存在します (--overwrite で上書き)", out.display());
            }
            fs::remove_file(&out)?;
        }

        let is_symlink = entry
            .unix_mode()
            .is_some_and(|m| m & 0o170000 == 0o120000);
        if is_symlink {
            let mut target = String::new();
            entry.read_to_string(&mut target)?;
            std::os::unix::fs::symlink(&target, &out)?;
            println!("  リンク展開: {} -> {target}", out.display());
        } else {
            let mut dst = File::create(&out)
                .with_context(|| format!("{} を作成できません", out.display()))?;
            io::copy(&mut entry, &mut dst)?;
            set_mode(&out, entry.unix_mode())?;
            files += 1;
            println!("  展開: {}", out.display());
        }
    }
    println!("完了: {}ファイルを {} に展開しました", files, dest.display());
    Ok(())
}

fn set_mode(path: &Path, mode: Option<u32>) -> Result<()> {
    if let Some(m) = mode {
        let perm = m & 0o7777;
        if perm != 0 {
            fs::set_permissions(path, fs::Permissions::from_mode(perm))?;
        }
    }
    Ok(())
}

fn cmd_list(archive: &Path) -> Result<()> {
    let file = File::open(archive)
        .with_context(|| format!("{} を開けません", archive.display()))?;
    let mut zip = ZipArchive::new(BufReader::new(file))
        .with_context(|| format!("{} はZipアーカイブとして読めません", archive.display()))?;

    println!("{:>12}  {:>12}  {:>5}  名前", "サイズ", "圧縮後", "比率");
    let mut total = 0u64;
    let mut total_compressed = 0u64;
    let count = zip.len();
    for i in 0..count {
        let entry = zip.by_index(i)?;
        let ratio = if entry.size() > 0 {
            format!(
                "{:.0}%",
                entry.compressed_size() as f64 / entry.size() as f64 * 100.0
            )
        } else {
            "-".to_string()
        };
        println!(
            "{:>12}  {:>12}  {:>5}  {}",
            human_size(entry.size()),
            human_size(entry.compressed_size()),
            ratio,
            entry_name(entry.name_raw(), entry.name()),
        );
        total += entry.size();
        total_compressed += entry.compressed_size();
    }
    println!(
        "合計: {}エントリ, {} -> {}",
        count,
        human_size(total),
        human_size(total_compressed),
    );
    Ok(())
}
