use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{symlink as unix_symlink, MetadataExt};
use std::path::Path;

use anyhow::Result;
use colored::Colorize;
use xxhash_rust::xxh3::xxh3_128;

pub fn find_ident_paths<'t>(
    dup_img_hash_paths: impl ExactSizeIterator<Item = (&'t [u8], &'t [String])>,
) -> Vec<(u128, Vec<String>)> {
    let mut ident_paths = vec![];

    dup_img_hash_paths
        .filter(|(_, vec)| vec.len() > 1)
        .for_each(|(_, slice)| {
            let mut exact_hash_paths: BTreeMap<u128, Vec<String>> = BTreeMap::new();

            slice.iter().for_each(|path| match fs::read(path) {
                Ok(bytes) => {
                    let hash = xxh3_128(&bytes);
                    exact_hash_paths.entry(hash).or_default().push(path.clone());
                }
                Err(e) => {
                    println!("{} Failed to read file: {} [{}]", "[ERR]".red(), path, e);
                }
            });

            exact_hash_paths.into_iter().for_each(|(hash, mut paths)| {
                if paths.len() > 1 {
                    paths.sort_by(|a, b| {
                        let meta_a = fs::metadata(a).expect("Failed to get metadata");
                        let meta_b = fs::metadata(b).expect("Failed to get metadata");
                        meta_a.mtime().cmp(&meta_b.mtime()).reverse()
                    });
                    ident_paths.push((hash, paths));
                }
            });
        });

    ident_paths
}

pub fn symlink_ident_files(output_path: &str, ident_paths: &[(u128, Vec<String>)]) -> Result<()> {
    if ident_paths.is_empty() {
        println!("No identical files found");
        return Ok(());
    }

    let count_align = ident_paths
        .iter()
        .map(|(_, paths)| paths.len())
        .sum::<usize>()
        .to_string()
        .len();

    fs::create_dir_all(format!("{}/ident", output_path))?;
    println!("{} Identical files:", "[IDENT]".yellow());

    let mut group_mark = '░';
    let mut ident_count = 0_usize;
    ident_paths.iter().for_each(|(hash, paths)| {
        paths.iter().for_each(|path| {
            println!("{ident_count:>count_align$} {group_mark} {}", path);

            let file_ext = Path::new(path)
                .extension()
                .expect("Failed to get file extension")
                .to_string_lossy();

            if let Err(e) = unix_symlink(
                path,
                format!(
                    "{}/ident/{}-{}.{}",
                    output_path,
                    base64_url::encode(&hash.to_le_bytes()),
                    ident_count,
                    file_ext
                ),
            ) {
                println!(
                    "{ident_count:>count_align$} {group_mark} {} Failed to create symlink for: {} [{}]",
                    "[ERR]".red(),
                    path,
                    e
                );
            }
            ident_count += 1;
        });

        if group_mark == '▓' {
            group_mark = '░';
        } else {
            group_mark = '▓';
        }
    });

    println!();
    println!(
        "{} Identical file symlinks was created in: \n{}/ident",
        "[INFO]".green(),
        output_path
    );

    Ok(())
}
