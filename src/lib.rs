//! # cls
//!
//! **cls** is a library and a binary to list files and directorys like `ls`
//! style and return a packed
//! sequence of files. This lib is industry oriented for Animation and VFX,
//! using a lot a frames sequences.
//! It is a fork of [fls](https://github.com/forticheprod/fls) from Fortiche
//! Production.
//! The main objective is to be the fastest as possible using rustlang.
//!
//! ## Key concept
//!
//! The key concept of the library is to pack frames sequences in a new
//! filename like `toto.[0158:0179].jpg`, the presentation used at BUF
//! Compagnie: the frame range is written between brackets, in place of the
//! frame number, with the padding of the files on disk. Missing frames split
//! the range, like `toto.[0158:0164,0166:0179].jpg`. It use a regex to
//! extract the frame number and pack the frames. The regex is `(?x)(.*)(\.|_)(?P<frames>[0-9]{2,9})\.(\w{2,5})$`.
//! It results in the limitations of only:
//!
//! - `.` or `_` as a separator between the filename and the frame number.
//! - 2 to 9 digits for the frame number.
//! - 2 to 5 characters for the extension.
//! - The frame number must be at the end of the filename.
//! - The frame number must be a number.
//! - The frame number must be a positive number.
//! - There is not filetering in the extension.
//!
//!
//! ## Command line
//!
//!
//! cls is also a command line tool to list directory and pack frames in
//! sequences. It's a bit like `ls` but for frames sequences.
//! The binary is called `cls`.
//!
//! ## Example
//!
//! In this example we use the recursive option to list all the files in the
//! directory and subdirectory.
//!
//! ```bash
//! $ cls --recursive ./samples/small
//! ./samples/small
//! ./samples/small/aaa.[001:005].tif
//! ./samples/small/foo_bar.exr
//! ```
//!
//! ## Library
//!
//! The library is the core of the binary, it's a rust library to list
//! directory and pack frames in sequences.
//!
//! ### listing content of directories
//!
//! #### parse_dir
//!
//! The [parse_dir] function list files and directories in the targeted
//! directory, take a `String` as input and return a [Paths] of the entries.
//! It use [std::fs::ReadDir], nothing much.
//!
//! #### recursive_dir
//!
//! The [recursive_dir] function list files and directories in the targeted
//! directory, take a `String` as inut and return a [Paths] of the
//! entries recursively. It use [jwalk] as the core of the parsing. It is really
//! efficiant with a lot of directories.
//!
//! ### pack frames
//!
//! The library is really simple to use, you can use the [basic_listing] or
//! [extended_listing] function to list directory and pack frames in sequences.
//!
//! The frame packing algorithm got a optimization when the amount of listed
//! files is bigger than 100 000 files.
//!
//! #### basic_listing
//!
//! The [basic_listing] function is the main function of the library it use a
//! list of filename as in input and pack the frame sequences using a new
//! filename like `toto.[0158:0179].jpg`
//!
//! #### extended_listing
//!
//! The [extended_listing] function is specialize to analyse exr frames really
//! similar to `rvls -l`
//! It take a `Vec<String>` of entries as an input
//! - Pack the frames
//! - Print the metada if the sequence is an exr sequence
//! - Return a Vector of path packed
//!
//! ### Example
//!
//! ```rust
//! use cls::{basic_listing, extended_listing, parse_dir, paths::{Paths,Join}, recursive_dir};
//!
//! fn main() {
//!    // Perform directory listing
//!   let in_paths: Paths = parse_dir("./samples/small");
//!
//!  // Generate results based on arguments
//! let results: String = basic_listing(in_paths, false).get_paths().join("\n");
//!
//! println!("{}", results)
//! }
//! ```
mod exr_metadata;
pub mod paths;
use crate::exr_metadata::read_meta;
use jwalk::WalkDir;
use lazy_static::lazy_static;
use paths::{New, Paths, PathsPacked};
use rayon::prelude::*;
use regex::{Captures, Regex};
use std::collections::HashMap;
use std::fs;
use std::{clone::Clone, path::PathBuf};

/// # parse_dir
/// List files and directories in the targeted directory, take a `String` as
/// input and return a `Vec<String>` of the entries.
pub fn parse_dir(input_path: &str) -> Paths {
    let paths_dir: fs::ReadDir = fs::read_dir(input_path).unwrap();
    Paths::from(
        paths_dir
            .filter_map(|entry| {
                entry
                    .ok()
                    .and_then(|e| e.path().file_name().map(PathBuf::from))
            })
            .collect::<Vec<PathBuf>>(),
    )
}

/// # Recursive walking
/// List files and directories in the targeted directory, take a `String` as
/// inut and return a `Vec<String>` of the entries recursively
pub fn recursive_dir(input_path: &str) -> Paths {
    Paths::from(
        WalkDir::new(input_path)
            .sort(true)
            .into_iter()
            .filter_map(|entry| entry.ok().and_then(|e| Some(e.path())))
            .collect::<Vec<PathBuf>>(),
    )
}

/// This function extract the matching group based on regex already compile to
/// a tuple of string. For exemple toto.458.jpg should return
/// (toto.***.jpg, 458)
///
/// The masked filename is only used internally, as the key to group the
/// frames of a same sequence: one `*` per digit, so two sequences with a
/// different padding are never mixed.
#[inline(always)]
fn extract_regex(x: &str) -> (String, String) {
    lazy_static! {
        static ref RE_CLS: Regex = Regex::new(r"(?x)(.*)(\.|_)(?P<frames>[0-9]{2,9})\.(\w{2,5})$")
            .expect("Can't compile regex");
    }
    let result_caps: Option<Captures> = RE_CLS.captures(x);
    match result_caps.and_then(|caps| caps.name("frames")) {
        None => (x.to_string(), "None".to_string()),
        Some(frames) => {
            // Only mask the frame number itself, not every occurence of the
            // same digits in the path
            let mut masked = x.to_string();
            masked.replace_range(frames.range(), &"*".repeat(frames.len()));
            (masked, frames.as_str().to_string())
        }
    }
}

/// SIMD-accelerated frame number extraction for filenames matching the pattern
/// Returns (masked_filename, frame_number) or falls back to original if not found
fn extract_regex_simd(x: &str) -> (String, String) {
    let bytes = x.as_bytes();
    let len = bytes.len();
    if len < 7 {
        return extract_regex(x);
    }
    let mut dot_pos = None;
    for i in (0..len).rev() {
        if bytes[i] == b'.' {
            dot_pos = Some(i);
            break;
        }
    }
    let dot = match dot_pos {
        Some(d) => d,
        None => return extract_regex(x),
    };
    let end = dot;
    let mut start = dot;
    while start > 0 && bytes[start - 1].is_ascii_digit() {
        start -= 1;
    }
    let digit_count = end - start;
    if digit_count < 2 || digit_count > 9 {
        return extract_regex(x);
    }
    if start < 2 || !(bytes[start - 1] == b'.' || bytes[start - 1] == b'_') {
        return extract_regex(x);
    }
    let ext_len = len - dot - 1;
    if ext_len < 2 || ext_len > 5 {
        return extract_regex(x);
    }
    let mut masked = x.to_string();
    masked.replace_range(start..end, &"*".repeat(digit_count));
    let frame = &x[start..end];
    (masked, frame.to_string())
}

/// Parse the result of a vector of string. This function use HashMap to pack
/// filename removed from the frame value.
fn parse_result(dir_scan: Paths, multithreaded: bool) -> HashMap<String, Vec<String>> {
    // Optimisation over PAR_THRESHOLD value, the parsing of the frame list
    // used rayon lib to paralelize the work. Result depends a lot from the
    // cpu number of thread may be put in a config file
    const PAR_THRESHOLD: usize = 100000;
    let extracted: Vec<(String, String)> = if (dir_scan.len() > PAR_THRESHOLD) | multithreaded {
        dir_scan
            .par_iter()
            .map(|path| extract_regex_simd(path.to_str().unwrap()))
            .collect()
    } else {
        dir_scan
            .iter()
            .map(|path| extract_regex_simd(path.to_str().unwrap()))
            .collect()
    };
    let mut paths_dict: HashMap<String, Vec<String>> = HashMap::with_capacity(extracted.len());
    for extraction in extracted {
        let vec1: Vec<String> = vec![extraction.1.clone()];
        paths_dict
            .entry(extraction.0)
            .and_modify(|value| (*value).push(extraction.1))
            .or_insert(vec1);
    }
    paths_dict
}

/// Check the continuity of a numbers' serie and return a vector of vector of
/// isize with the continuity group
fn group_continuity(data: &[isize]) -> Vec<Vec<isize>> {
    let mut slice_start: usize = 0;
    let mut result: Vec<&[isize]> = Vec::new();
    for i in 1..data.len() {
        if data[i - 1] + 1 != data[i] {
            result.push(&data[slice_start..i]);
            slice_start = i;
        }
    }
    if !data.is_empty() {
        result.push(&data[slice_start..]);
    }
    result.iter().map(|x| x.to_vec()).collect()
}

/// Basic function to:
/// - convert vector of string into vector of isize
/// - analyse the continuity
/// - convert group of continuity into a concat string
///
/// The frames keep the padding they have on disk, a continuity group is
/// written `first:last` and the groups are separated by a `,`, for exemple
/// `0001:0003,0005`
fn create_frame_string(value: Vec<String>) -> String {
    // Every frame of a sequence has the same amount of digits
    let width: usize = value.first().map_or(0, |frame| frame.len());
    let mut converted_vec_isize: Vec<isize> = value
        .into_iter()
        .map(|x| x.parse().expect("Failed to parse integer"))
        .collect();
    converted_vec_isize.sort();
    let group_continuity: Vec<Vec<isize>> = group_continuity(&converted_vec_isize);
    // Concatenation of continuity group in a string
    group_continuity
        .into_iter()
        .map(|x| {
            if x.len() == 1 {
                format!("{:0width$}", x[0])
            } else {
                format!(
                    "{:0width$}:{:0width$}",
                    x.first().unwrap(),
                    x.last().unwrap()
                )
            }
        })
        .collect::<Vec<String>>()
        .join(",")
}

/// Split a masked filename around its frame number and return what is before
/// and what is after, for exemple (`toto.`, `.jpg`) for `toto.***.jpg` and a
/// width of 3.
///
/// The frame number is always right before the `.` of the extension.
fn split_masked(masked: &str, width: usize) -> (&str, &str) {
    let end: usize = masked.rfind('.').expect("A sequence has an extension");
    (&masked[..end - width], &masked[end..])
}

/// Write a sequence the way it is presented at BUF Compagnie: the frame range
/// is between brackets, in place of the frame number, for exemple
/// `toto.[0158:0179].jpg`
fn pack_sequence(masked: &str, frames: Vec<String>) -> String {
    let (head, tail) = split_masked(masked, frames[0].len());
    format!("{}[{}]{}", head, create_frame_string(frames), tail)
}

/// # basic_listing
///
///
/// ## Description
///
/// This function is the main function of the library it use a list of
/// filename as in input and pack the frame sequences using a new filename
/// like `toto.[0158:0179].jpg`
///
/// It take a `Vec<String>` of entries as an input
///  - Pack the frames
/// - Return a Vector of path packed
///
/// ## Example
///
/// ### Example of output
///
/// ```bash
/// ./samples/small/aaa.[001:005].tif
/// ./samples/small/foo_bar.exr
/// ```
///
/// ### Example of output with missing frames
///
/// ```bash
/// ./samples/big/RenderPass_Ncam_1_[00000:00041,00043:00096].exr
/// ```
///
/// ### Example as a library
///
/// ```rust
/// use cls::{basic_listing, parse_dir, paths::{Paths,Join}};
///
/// fn main() {
///     // Perform directory listing
///     let in_paths: Paths = parse_dir("./samples/small");
///
///     // Generate results based on arguments
///     let results: String = basic_listing(in_paths, false).get_paths().join("\n");
///
///      println!("{}", results)
/// }
/// ```
pub fn basic_listing(frames: Paths, multithreaded: bool) -> PathsPacked {
    let frames_dict: HashMap<String, Vec<String>> = parse_result(frames, multithreaded);
    let mut frames_list: Vec<String> = frames_dict
        .into_iter()
        .map(|(key, value)| {
            if value[0] == "None" && value.len() == 1 {
                key
            } else {
                pack_sequence(&key, value)
            }
        })
        .collect();
    frames_list.sort();

    let paths_packed_data = frames_list
        .iter()
        .map(|s| PathBuf::from(s)) // Convert to PathBuf
        .collect::<Vec<PathBuf>>();

    PathsPacked::from(paths_packed_data)
}

/// This function is intented to check if a file is an exr to call exr module
/// and print the exr metadata of the file
fn get_exr_metada(root_path: &String, path: &String) -> String {
    if path.ends_with(".exr") {
        // Join as a path, the root is not always ending with a separator
        let path: PathBuf = PathBuf::from(root_path).join(path);
        read_meta(path.to_string_lossy().into_owned())
    } else {
        "Not an exr".to_string()
    }
}

/// # extended_listing
///
///
/// ## Description
///
/// This function is specialize to analyse exr frames really similar to
/// `rvls -l`
///
/// It take a `Vec<String>` of entries as an input
///  - Pack the frames
///  - Print the metada if the sequence is an exr sequence
///  - Return a Vector of path packed
///
/// ## Example
///
/// ### Example of output
/// ```bash
/// ./samples/small/RenderPass_Beauty_1_[00000:00009].exr    1920x1080, RGBA
/// ```
/// ### Example of output with non exr file
/// ```bash
/// ./samples/small/foo.exr    Not an exr
/// ```
pub fn extended_listing(root_path: String, frames: Paths, multithreaded: bool) -> PathsPacked {
    let frames_dict: HashMap<String, Vec<String>> = parse_result(frames, multithreaded);
    let mut out_frames: PathsPacked = PathsPacked::new_empty();
    for (key, value) in frames_dict {
        if value[0] == "None" && value.len() == 1 {
            out_frames.push_metadata(get_exr_metada(&root_path, &key));
            out_frames.push_paths(key.into());
        } else {
            // The metadata are read from the first listed frame of the sequence
            let first: &String = value.first().unwrap();
            let (head, tail) = split_masked(&key, first.len());
            let new_path: String = format!("{}{}{}", head, first, tail);
            out_frames.push_metadata(get_exr_metada(&root_path, &new_path));
            out_frames.push_paths(pack_sequence(&key, value).into());
        }
    }
    out_frames
}

/// Unitest
#[test]
fn test_parse_dir() {
    let source = "./samples/small".to_string();
    assert_eq!(6, crate::parse_dir(&source).len());
}
#[test]
fn test_handle_none() {
    let source: &str = "foobar.exr";
    let expected: (String, String) = (source.to_string(), "None".to_string());
    assert_eq!(expected, extract_regex(source))
}

#[test]
fn test_regex_ascii_digits_only() {
    let source: &str = "toto_٠٠١.exr";
    let expected: (String, String) = (source.to_string(), "None".to_string());
    assert_eq!(expected, extract_regex(source));
    assert_eq!(expected, extract_regex_simd(source));
}

#[test]
fn test_regex_simple() {
    let source: &str = "RenderPass_Beauty_1_00000.exr";
    let expected: (String, String) = (
        "RenderPass_Beauty_1_*****.exr".to_string(),
        "00000".to_string(),
    );
    assert_eq!(expected, extract_regex(source))
}
#[test]
fn test_parse_string() {
    let source: Paths = Paths::from(vec![
        "toto.001.tiff".into(),
        "toto.002.tiff".into(),
        "toto.003.tiff".into(),
        "foo.exr".into(),
    ]);
    let vec_toto: Vec<String> = vec!["001".to_string(), "002".to_string(), "003".to_string()];
    let vec_foo: Vec<String> = vec!["None".to_string()];
    let expected: HashMap<String, Vec<String>> = HashMap::from([
        ("toto.***.tiff".to_string(), vec_toto),
        ("foo.exr".to_string(), vec_foo),
    ]);
    assert_eq!(expected, parse_result(source, false));
}
#[test]
fn test_continuity() {
    let source: Vec<isize> = vec![1, 2, 3, 5, 6, 7, 11, 12];
    let expected: Vec<Vec<isize>> = vec![vec![1, 2, 3], vec![5, 6, 7], vec![11, 12]];
    assert_eq!(expected, group_continuity(&source));
}
#[test]
fn test_create_frame_string() {
    let source: Vec<String> = vec![
        "001".to_string(),
        "005".to_string(),
        "003".to_string(),
        "002".to_string(),
    ];
    let expected: String = "001:003,005".to_string();
    assert_eq!(expected, create_frame_string(source));
}
#[test]
fn test_regex_mask_only_frames() {
    let source: &str = "shot_010/toto_010.exr";
    let expected: (String, String) = ("shot_010/toto_***.exr".to_string(), "010".to_string());
    assert_eq!(expected, extract_regex(source));
    assert_eq!(expected, extract_regex_simd(source));
}
#[test]
fn test_pack_sequence() {
    let source: Vec<String> = (0..=96).map(|x| format!("{:05}", x)).collect();
    let expected: String = "RenderPass_Pcam_1_[00000:00096].exr".to_string();
    assert_eq!(
        expected,
        pack_sequence("RenderPass_Pcam_1_*****.exr", source)
    );
}
#[test]
fn test_pack_sequence_single_frame() {
    let source: Vec<String> = vec!["074".to_string()];
    let expected: String = "RenderPass_Occlusion_1_[074].exr".to_string();
    assert_eq!(
        expected,
        pack_sequence("RenderPass_Occlusion_1_***.exr", source)
    );
}
#[test]
fn test_basic_listing() {
    let source: Paths = Paths::from(vec![
        "toto.0158.jpg".into(),
        "toto.0159.jpg".into(),
        "toto.0161.jpg".into(),
        "toto.160.jpg".into(),
        "foo.exr".into(),
    ]);
    let expected: Vec<PathBuf> = vec![
        "foo.exr".into(),
        "toto.[0158:0159,0161].jpg".into(),
        "toto.[160].jpg".into(),
    ];
    assert_eq!(expected, basic_listing(source, false).get_paths().to_vec());
}
