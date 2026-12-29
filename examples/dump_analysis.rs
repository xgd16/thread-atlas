//! Developer utility: dump the analyser output for a Python file.
//!
//! ```sh
//! cargo run --example dump_analysis -- samples/support_studio.py
//! cargo run --example dump_analysis -- samples/multi_file/main.py samples/multi_file
//! ```

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.first() else {
        eprintln!("usage: dump_analysis <file.py> [project-root]");
        std::process::exit(2);
    };
    let absolute = std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
    let text = std::fs::read_to_string(&absolute).expect("read Python file");
    let root = args
        .get(1)
        .map(|value| {
            std::fs::canonicalize(value)
                .unwrap_or_else(|_| PathBuf::from(value))
                .to_string_lossy()
                .into_owned()
        })
        .or_else(|| {
            absolute
                .parent()
                .map(|parent| parent.to_string_lossy().into_owned())
        });
    let path_string = absolute.to_string_lossy().into_owned();
    let analysis = thread_atlas::parser::analyze(
        thread_atlas::parser::SourceDocument {
            path: path_string,
            language: "python".into(),
            version: 1,
            text,
        },
        root,
        &mut |candidate| std::fs::read_to_string(candidate).ok(),
    );
    println!("{}", serde_json::to_string_pretty(&analysis).unwrap());
}
