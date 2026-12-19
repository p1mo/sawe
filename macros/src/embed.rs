use proc_macro2::{Literal, TokenStream, TokenTree};
use proc_macro_crate::FoundCrate;
use quote::{format_ident, quote};
use std::{
    any::Any,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    thread,
};

type Result<T> = std::result::Result<T, String>;

const TRACK_ORIGINALS: bool = true;
/// Nested asset trees are usually wide, not deep. Past this, a symlink cycle
/// that canonicalisation could not name is more likely than a real tree.
const MAX_DEPTH: usize = 256;
/// Compress a bounded batch so a large tree does not hold every encoded
/// buffer and its token literal at the same time.
const PACK_BATCH: usize = 64;

/// Expand `embed_dir!` into a `sawe::fsread::Directory`.
///
/// The walk is depth-first and sorted. A directory entry is emitted before the
/// entries under it, at every level, so nested files are part of the embed.
///
/// # Errors
///
/// Returns a message suitable for `compile_error!` when the invocation, the
/// directory tree, or compression is invalid. Broken symlinks, unreadable
/// entries, and symlink cycles are errors: a nested tree is never embedded
/// only in part, and a cycle cannot hang the compiler.
pub fn expand(input: TokenStream) -> Result<TokenStream> {
    let options = Options::parse(input)?;

    let manifest =
        env::var("CARGO_MANIFEST_DIR").map_err(|_| "CARGO_MANIFEST_DIR is not set".to_owned())?;
    let root = PathBuf::from(manifest).join(&options.path);
    let krate = sawe_crate()?;
    embed_directory(&root, options.show_root, options.profile, &krate)
}

fn sawe_crate() -> Result<TokenStream> {
    Ok(
        match proc_macro_crate::crate_name("sawe")
            .map_err(|e| format!("`sawe` must be a dependency: {e}"))?
        {
            FoundCrate::Itself => quote!(crate),
            FoundCrate::Name(name) => {
                let name = format_ident!("{}", name);
                quote!(::#name)
            }
        },
    )
}

fn embed_directory(
    root: &Path,
    show_root: bool,
    profile: Profile,
    krate: &TokenStream,
) -> Result<TokenStream> {
    if !root.exists() {
        return Err(format!("directory does not exist: {}", root.display()));
    }
    if !root.is_dir() {
        return Err(format!("not a directory: {}", root.display()));
    }

    let mut items = Vec::new();
    let mut ancestors = Vec::new();
    collect(
        root,
        &root_prefix(root, show_root)?,
        &mut items,
        &mut ancestors,
        0,
    )?;

    // Literals are built per batch. The compressed `Vec` is dropped as soon as
    // its byte-string token exists, instead of after the whole tree is packed.
    let mut entries = TokenStream::new();
    for batch in items.chunks(PACK_BATCH) {
        let packed = pack_all(batch, profile)?;
        if packed.len() != batch.len() {
            return Err(
                "internal error: compression workers returned the wrong number of buffers".into(),
            );
        }
        for (item, bytes) in batch.iter().zip(packed) {
            entries.extend(entry(item, bytes, krate, profile));
        }
    }

    Ok(quote!(#krate::fsread::Directory { entries: vec![#entries] }))
}

// ---------------------------------------------------------------------------
// Argument parsing (path first, remaining options in any order)
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Options {
    path: String,
    show_root: bool,
    profile: Profile,
}

impl Options {
    fn parse(input: TokenStream) -> Result<Self> {
        let mut segments = split_commas(input).into_iter();
        let path = parse_path(segments.next().as_deref())?;

        let (mut show_root, mut profile) = (None, None);
        for segment in segments {
            if segment.is_empty() {
                continue;
            }
            if let Some(flag) = parse_bool(&segment) {
                set_once(&mut show_root, flag, "show_root flag")?;
                continue;
            }
            match segment.as_slice() {
                [TokenTree::Literal(lit)] => {
                    return Err(format!(
                        "unexpected literal `{lit}`; the path must be the first argument and can only be given once"
                    ));
                }
                tokens => {
                    let value = Profile::from_name(&profile_name(tokens)?)?;
                    set_once(&mut profile, value, "compression profile")?;
                }
            }
        }

        Ok(Options {
            path,
            show_root: show_root.unwrap_or(false),
            profile: profile.unwrap_or(Profile::None),
        })
    }
}

/// `true` / `false` are identifiers in current rustc, but accept a literal too
/// so a toolchain that tokenises them as bool literals still parses.
fn parse_bool(tokens: &[TokenTree]) -> Option<bool> {
    let text = match tokens {
        [TokenTree::Ident(ident)] => ident.to_string(),
        [TokenTree::Literal(lit)] => lit.to_string(),
        _ => return None,
    };
    match text.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_path(segment: Option<&[TokenTree]>) -> Result<String> {
    let Some([TokenTree::Literal(lit)]) = segment else {
        return Err("the first argument must be the directory path as a string literal".into());
    };
    let text = lit.to_string();
    text.strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .filter(|t| !t.is_empty() && !t.contains('\\'))
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "the path must be a plain, non-empty string literal without escapes (use `/` as separator), got {text}"
            )
        })
}

fn split_commas(input: TokenStream) -> Vec<Vec<TokenTree>> {
    let (mut segments, mut current) = (Vec::new(), Vec::new());
    for token in input {
        match token {
            TokenTree::Punct(p) if p.as_char() == ',' => {
                segments.push(std::mem::take(&mut current))
            }
            token => current.push(token),
        }
    }
    segments.push(current);
    segments
}

fn profile_name(tokens: &[TokenTree]) -> Result<String> {
    let well_formed = tokens.iter().all(|t| match t {
        TokenTree::Ident(_) => true,
        TokenTree::Punct(p) => p.as_char() == ':',
        _ => false,
    });

    match tokens.last() {
        Some(TokenTree::Ident(last)) if well_formed => Ok(last.to_string()),
        _ => Err(format!(
            "unrecognised option `{}`; expected `true`/`false` or a compression profile \
             (the path must be the first argument)",
            tokens.iter().map(ToString::to_string).collect::<String>()
        )),
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T, what: &str) -> Result<()> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(format!("{what} given more than once")),
    }
}

// ---------------------------------------------------------------------------
// Compression
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Profile {
    None,
    Fast,
    Balanced,
    Best,
    Maximum,
}

impl Profile {
    fn from_name(name: &str) -> Result<Self> {
        Ok(match name {
            "None" => Self::None,
            "Fast" => Self::Fast,
            "Balanced" => Self::Balanced,
            "Best" => Self::Best,
            "Maximum" => Self::Maximum,
            other => {
                return Err(format!(
                "unknown compression profile `{other}`; use None, Fast, Balanced, Best, or Maximum"
            ))
            }
        })
    }

    fn codec(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Fast => "Lz4",
            Self::Balanced | Self::Best => "Zstd",
            Self::Maximum => "Brotli",
        }
    }

    fn compress(self, data: &[u8]) -> Result<Vec<u8>> {
        fn zstd(data: &[u8], level: i32) -> Result<Vec<u8>> {
            zstd::bulk::compress(data, level).map_err(|e| format!("zstd compression failed: {e}"))
        }

        match self {
            Self::None => Err("no compressor for profile `None`".into()),
            Self::Fast => Ok(lz4_flex::compress_prepend_size(data)),
            Self::Balanced => zstd(data, 3),
            Self::Best => zstd(data, 15),
            Self::Maximum => {
                let mut encoder = brotli::CompressorWriter::new(Vec::new(), 4096, 11, 22);
                encoder
                    .write_all(data)
                    .map_err(|e| format!("brotli compression failed: {e}"))?;
                Ok(encoder.into_inner())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Directory walk
// ---------------------------------------------------------------------------

/// A directory (`file == None`) or a file with its canonical absolute path.
/// Paths are checked for UTF-8 once, here, so code generation cannot fail.
struct Item {
    /// Virtual path using `/`, independent of the host separator.
    relative: String,
    file: Option<String>,
}

fn utf8(path: &Path) -> Result<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("path is not valid UTF-8: {}", path.display()))
}

fn root_prefix(root: &Path, show_root: bool) -> Result<String> {
    if !show_root {
        return Ok(String::new());
    }
    match root.file_name() {
        Some(name) => name
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("directory name is not valid UTF-8: {}", root.display())),
        None => Ok(String::new()),
    }
}

fn join_rel(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_owned()
    } else {
        format!("{parent}/{name}")
    }
}

/// Strip the Windows verbatim prefix so `include_bytes!` sees a normal path.
fn include_bytes_path(path: &Path) -> Result<String> {
    let text = utf8(path)?;
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return Ok(format!(r"\\{rest}"));
    }
    Ok(text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned())
}

/// Depth-first, sorted walk: a directory entry comes before its children,
/// and each nested directory is walked the same way.
fn collect(
    dir: &Path,
    rel: &str,
    items: &mut Vec<Item>,
    ancestors: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(format!(
            "directory tree is deeper than {MAX_DEPTH} at {}; refusing to embed it",
            dir.display()
        ));
    }

    // Identity is the canonical directory. A symlink back to an ancestor would
    // otherwise recurse forever inside the compiler.
    let canon =
        fs::canonicalize(dir).map_err(|e| format!("cannot resolve {}: {e}", dir.display()))?;
    if ancestors.contains(&canon) {
        return Err(format!(
            "symlink cycle: {} resolves to {}, which is already on the embed path",
            dir.display(),
            canon.display()
        ));
    }
    ancestors.push(canon);
    let result = collect_entries(dir, rel, items, ancestors, depth);
    ancestors.pop();
    result
}

fn collect_entries(
    dir: &Path,
    rel: &str,
    items: &mut Vec<Item>,
    ancestors: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<()> {
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| format!("cannot read an entry of {}: {e}", dir.display()))?;
        let file_name = entry.file_name();
        let name = file_name
            .to_str()
            .ok_or_else(|| format!("path is not valid UTF-8: {}", entry.path().display()))?;
        names.push((name.to_owned(), entry.path()));
    }
    names.sort_unstable_by(|a, b| a.0.cmp(&b.0));

    for (name, path) in names {
        let child = join_rel(rel, &name);
        classify(&path, child, items, ancestors, depth)?;
    }
    Ok(())
}

fn classify(
    path: &Path,
    rel: String,
    items: &mut Vec<Item>,
    ancestors: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<()> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
    let file_type = meta.file_type();

    if file_type.is_symlink() {
        let target = fs::metadata(path)
            .map_err(|e| format!("cannot follow symlink {}: {e}", path.display()))?;
        if target.is_dir() {
            items.push(Item {
                relative: rel.clone(),
                file: None,
            });
            collect(path, &rel, items, ancestors, depth + 1)?;
        } else if target.is_file() {
            items.push(file_item(path, rel)?);
        }
        // Symlink to a socket, fifo, or device: nothing to embed.
        return Ok(());
    }

    if file_type.is_dir() {
        items.push(Item {
            relative: rel.clone(),
            file: None,
        });
        collect(path, &rel, items, ancestors, depth + 1)?;
    } else if file_type.is_file() {
        items.push(file_item(path, rel)?);
    }
    Ok(())
}

fn file_item(path: &Path, relative: String) -> Result<Item> {
    let absolute =
        fs::canonicalize(path).map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;
    Ok(Item {
        relative,
        file: Some(include_bytes_path(&absolute)?),
    })
}

// ---------------------------------------------------------------------------
// Compression driver (workers return plain bytes; the literal is built on
// the calling thread so the buffer can be dropped immediately) and codegen
// ---------------------------------------------------------------------------

/// `Some(bytes)` if the file is stored compressed, `None` if it is embedded as is.
fn pack(item: &Item, profile: Profile) -> Result<Option<Vec<u8>>> {
    let Some(file) = item.file.as_deref().filter(|_| profile != Profile::None) else {
        return Ok(None);
    };
    let data = fs::read(file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let mut packed = profile
        .compress(&data)
        .map_err(|e| format!("{file}: {e}"))?;

    if packed.len() >= data.len() {
        return Ok(None);
    }
    packed.shrink_to_fit();
    Ok(Some(packed))
}

fn worker_count(items: &[Item], profile: Profile) -> usize {
    if profile == Profile::None || items.len() <= 1 {
        return 1;
    }
    thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(items.len())
}

/// Packs items in order. Compression runs on several threads when a profile is
/// active. Worker failures, including panics, come back as an error message.
fn pack_all(items: &[Item], profile: Profile) -> Result<Vec<Option<Vec<u8>>>> {
    let threads = worker_count(items, profile);
    if threads <= 1 {
        return items.iter().map(|item| pack(item, profile)).collect();
    }

    let chunk_size = items.len().div_ceil(threads);
    thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in items.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .map(|item| pack(item, profile))
                    .collect::<Result<Vec<_>>>()
            }));
        }

        let mut packed = Vec::with_capacity(items.len());
        let mut error = None;
        for handle in handles {
            match handle.join() {
                Ok(Ok(part)) if error.is_none() => packed.extend(part),
                Ok(Ok(_)) => {}
                Ok(Err(err)) => {
                    error.get_or_insert(err);
                }
                Err(payload) => {
                    error.get_or_insert_with(|| {
                        format!("worker thread panicked: {}", panic_message(&*payload))
                    });
                }
            }
        }
        match error {
            Some(err) => Err(err),
            None => Ok(packed),
        }
    })
}

fn entry(
    item: &Item,
    packed: Option<Vec<u8>>,
    krate: &TokenStream,
    profile: Profile,
) -> TokenStream {
    let path = &item.relative;
    let Some(file) = item.file.as_deref() else {
        return quote!(#krate::fsread::Entry::embedded_dir(::std::path::PathBuf::from(#path)),);
    };

    let (data, codec) = match packed {
        None => (quote!(include_bytes!(#file)), "None"),
        Some(bytes) => {
            let bytes = Literal::byte_string(&bytes);
            // The compressed bytes are a literal, so cargo cannot track the original.
            // The unused const (not part of the final binary) depends on it instead.
            let data = if TRACK_ORIGINALS {
                quote!({ const _: &[u8] = include_bytes!(#file); #bytes })
            } else {
                quote!(#bytes)
            };
            (data, profile.codec())
        }
    };
    let codec = format_ident!("{}", codec);

    quote!(#krate::fsread::Entry::embedded_file(
        ::std::path::PathBuf::from(#path),
        #data,
        #krate::fsread::Codec::#codec
    ),)
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown panic")
}