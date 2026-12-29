//! Package only the four files selected by the web build.
use anyhow::{ensure, Context, Result};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(args.next().context("missing web directory")?);
    let target = PathBuf::from(args.next().context("missing archive path")?);
    let mut tmp = tempfile::NamedTempFile::new_in(target.parent().context("no output directory")?)?;
    let mut zip = ZipWriter::new(tmp.as_file_mut());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut n = 0;
    for arg in args {
        let name = arg.to_str().context("missing filename")?;
        ensure!(
            Path::new(name).file_name() == Some(arg.as_os_str()),
            "expected filename"
        );
        zip.start_file(name, options)?;
        io::copy(&mut fs::File::open(dir.join(name))?, &mut zip)?;
        n += 1
    }
    ensure!(n > 0, "empty archive");
    zip.finish()?;
    tmp.persist(target)?;
    Ok(())
}
