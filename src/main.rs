use rivalgrid::analyze::{analyze, Config};
use rivalgrid::eval::run_eval;
use rivalgrid::model::ingest;
use rivalgrid::report::{html_report, json_report, markdown_report, text_report};
use rivalgrid::sample::SAMPLE_JSON;
use std::process::ExitCode;

fn usage() -> &'static str {
    "rivalgrid scores a competitor feature matrix: coverage, pricing, parity, gaps, segment fit, and roadmap implications.\n\
     \n\
     Usage:\n\
       rivalgrid demo\n\
       rivalgrid eval\n\
       rivalgrid analyze --input <file.json|file.csv> [--format text|markdown|html|json] [--stale-days 180] [--low-confidence 0.6] [--out <dir>]\n\
     \n\
     Exit codes: 0 ok, 1 evaluation failure, 2 refused input or bad flags."
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("demo") => {
            let dataset = ingest(SAMPLE_JSON).expect("sample parses");
            let analysis = analyze(&dataset, &Config::default());
            print!("{}", text_report(&analysis));
            ExitCode::from(0)
        }
        Some("eval") => {
            let gates = run_eval();
            let mut failed = 0;
            for gate in &gates {
                println!(
                    "{} {} ({})",
                    if gate.passed { "pass" } else { "FAIL" },
                    gate.name,
                    gate.detail
                );
                if !gate.passed {
                    failed += 1;
                }
            }
            println!("{} of {} gates passed", gates.len() - failed, gates.len());
            ExitCode::from(if failed == 0 { 0 } else { 1 })
        }
        Some("analyze") => analyze_command(&args[1..]),
        _ => {
            println!("{}", usage());
            ExitCode::from(2)
        }
    }
}

fn analyze_command(args: &[String]) -> ExitCode {
    let mut input: Option<String> = None;
    let mut format = "text".to_string();
    let mut out_dir: Option<String> = None;
    let mut config = Config::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--input" => {
                i += 1;
                input = args.get(i).cloned();
            }
            "--format" => {
                i += 1;
                format = args.get(i).cloned().unwrap_or_default();
            }
            "--out" => {
                i += 1;
                out_dir = args.get(i).cloned();
            }
            "--stale-days" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<i64>().ok()) {
                    Some(days) if days > 0 => config.stale_days = days,
                    _ => {
                        eprintln!("--stale-days needs a positive whole number");
                        return ExitCode::from(2);
                    }
                }
            }
            "--low-confidence" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<f64>().ok()) {
                    Some(value) if (0.0..=1.0).contains(&value) => {
                        config.low_confidence = value
                    }
                    _ => {
                        eprintln!("--low-confidence needs a number between 0 and 1");
                        return ExitCode::from(2);
                    }
                }
            }
            other => {
                eprintln!("unknown flag: {}", other);
                println!("{}", usage());
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let Some(path) = input else {
        eprintln!("analyze needs --input <file>");
        println!("{}", usage());
        return ExitCode::from(2);
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) => {
            eprintln!("cannot read {}: {}", path, error);
            return ExitCode::from(2);
        }
    };
    let dataset = match ingest(&content) {
        Ok(dataset) => dataset,
        Err(problems) => {
            eprintln!("input refused, {} problem(s):", problems.len());
            for problem in &problems {
                eprintln!("- {}", problem);
            }
            return ExitCode::from(2);
        }
    };
    let analysis = analyze(&dataset, &config);
    if let Some(dir) = out_dir {
        if let Err(error) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create {}: {}", dir, error);
            return ExitCode::from(2);
        }
        let files = [
            ("report.txt", text_report(&analysis)),
            ("report.md", markdown_report(&analysis)),
            ("report.html", html_report(&analysis)),
            ("report.json", json_report(&analysis)),
        ];
        for (name, body) in files {
            let target = format!("{}/{}", dir.trim_end_matches('/'), name);
            if let Err(error) = std::fs::write(&target, body) {
                eprintln!("cannot write {}: {}", target, error);
                return ExitCode::from(2);
            }
            println!("wrote {}", target);
        }
        return ExitCode::from(0);
    }
    match format.as_str() {
        "text" => print!("{}", text_report(&analysis)),
        "markdown" | "md" => print!("{}", markdown_report(&analysis)),
        "html" => print!("{}", html_report(&analysis)),
        "json" => print!("{}", json_report(&analysis)),
        other => {
            eprintln!("unknown format: {}", other);
            return ExitCode::from(2);
        }
    }
    ExitCode::from(0)
}
