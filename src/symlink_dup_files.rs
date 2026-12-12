use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::{symlink as unix_symlink, MetadataExt};
use std::path::Path;

use anyhow::Result;
use colored::Colorize;

pub fn symlink_dup_files<'t>(
    output_path: &str,
    dup_img_hash_paths: impl ExactSizeIterator<Item = (&'t [u8], &'t [String])>,
    ident_paths: &[(u128, Vec<String>)],
) -> Result<()> {
    let ident_set: HashSet<&str> = ident_paths
        .iter()
        .flat_map(|(_, paths)| paths.iter().map(String::as_str))
        .collect();

    if dup_img_hash_paths.len() == 0 {
        println!("No duplicate images found");
        return Ok(());
    }

    let count_align = dup_img_hash_paths.len().to_string().len();
    let mut dup_groups: Vec<(&'t [u8], Vec<String>)> = vec![];

    dup_img_hash_paths
        .filter(|(_, vec)| vec.len() > 1)
        .for_each(|(hash, slice)| {
            let mut vec: Vec<_> = slice
                .iter()
                .filter(|path| !ident_set.contains(path.as_str()))
                .cloned()
                .collect();

            if vec.len() <= 1 {
                return;
            }

            vec.sort_by(|a, b| {
                let meta_a = fs::metadata(a).expect("Failed to get metadata");
                let meta_b = fs::metadata(b).expect("Failed to get metadata");
                let size_a = meta_a.size();
                let size_b = meta_b.size();
                let mtime_a = meta_a.mtime();
                let mtime_b = meta_b.mtime();
                if size_a == size_b {
                    mtime_a.cmp(&mtime_b).reverse()
                } else {
                    size_a.cmp(&size_b)
                }
            });

            dup_groups.push((hash, vec));
        });

    if dup_groups.is_empty() {
        println!("No non-identical duplicate images found");
        return Ok(());
    }

    fs::create_dir_all(format!("{}/dup", output_path))?;
    println!("{} Duplicate images:", "[DUP]".yellow());

    let mut group_mark = '░';
    let mut dup_count = 0_usize;
    dup_groups.into_iter().for_each(|(hash, vec)| {
        vec.iter().for_each(|path| {
            println!("{dup_count:>count_align$} {group_mark} {}", path);

            let file_ext = Path::new(path)
                .extension()
                .expect("Failed to get file extension")
                .to_string_lossy();

            if let Err(e) = unix_symlink(
                path,
                format!(
                    "{}/dup/{}-{}.{}",
                    output_path,
                    base64_url::encode(hash),
                    dup_count,
                    file_ext
                ),
            ) {
                println!(
                    "{dup_count:>count_align$} {group_mark} {} Failed to create symlink for: {} [{}]",
                    "[ERR]".red(),
                    path,
                    e
                );
            }
            dup_count += 1;
        });

        if group_mark == '▓' {
            group_mark = '░';
        } else {
            group_mark = '▓';
        }
    });

    println!();
    println!(
        "{} Duplicate image symlinks was created in: \n{}/dup",
        "[INFO]".green(),
        output_path
    );

    Ok(())
}
