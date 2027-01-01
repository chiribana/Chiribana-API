//! Android-only measurement harness. Run in a new disposable directory.
use serde_json::{json, Value};
use std::{fs, process::Command, thread, time::Instant};

fn call(bin: &str, cmd: &str) -> Value {
    let output = Command::new(bin).arg(cmd).output().unwrap();
    assert!(output.status.success());
    let mut v: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(v["ok"] == true && v["apiVersion"] == 1, "{cmd}: {}", v["error"]);
    v["data"].take()
}

fn initial(bin: &str) -> Value {
    let mut v = json!({});
    for batch in
        [&["modules.list", "groups.list", "system.info"][..], &["zygisk.status", "zygisk.plan"][..]]
    {
        thread::scope(|s| {
            let children: Vec<_> =
                batch.iter().map(|cmd| (cmd, s.spawn(move || call(bin, cmd)))).collect();
            for (cmd, child) in children {
                v[*cmd] = child.join().unwrap();
            }
        });
    }
    v
}

fn stats(mut us: Vec<u64>) -> Value {
    us.sort_unstable();
    let n = us.len();
    let p = |i: usize| us[(n * i).div_ceil(100) - 1];
    json!({"samples":n,"p50Us":p(50),"p95Us":p(95),"p99Us":p(99),"meanUs":us.iter().sum::<u64>()/n as u64})
}
fn main() {
    let mode = std::env::args().nth(1);
    let same = mode.as_deref() == Some("snapshots");
    let compare = same || mode.as_deref() == Some("compare");
    let mut report = json!({});
    fs::create_dir("modules").unwrap();
    let mut count = 0;
    for size in [5, 100, 500] {
        while count < size {
            let id = format!("demo{count}");
            let dir = std::path::Path::new("modules").join(&id);
            fs::create_dir_all(dir.join("bin")).unwrap();
            fs::write(
                dir.join("module.prop"),
                format!("id={id}\nversion=1\nversionCode=1\nname={id}\n"),
            )
            .unwrap();
            fs::write(dir.join("chiribana.json"),json!({"api":1,"id":id,"provides":{"status":{"methods":["get"],"queries":["get"]}}}).to_string()).unwrap();
            fs::write(dir.join("bin/chiribana-provider"), "").unwrap();
            count += 1;
        }
        let expected = initial("./old");
        let modules = expected["modules.list"]["modules"].as_array().unwrap();
        assert_eq!(modules.len(), size);
        assert!(modules.iter().all(|m| m["valid"] == true));
        let n = match size {
            5 => 200,
            100 => 50,
            _ => 20,
        };
        let mut old = vec![];
        let mut new = vec![];
        for i in 0..n + 2 {
            for legacy in [i % 2 == 0, i % 2 != 0] {
                if !legacy && !compare {
                    continue;
                }
                let start = Instant::now();
                let result = if legacy && !same {
                    initial("./old")
                } else {
                    call(if legacy { "./old" } else { "./new" }, "dashboard.snapshot")
                };
                let us = start.elapsed().as_micros() as u64;
                assert!(expected == result, "inconsistent dashboard at size {size}");
                if i >= 2 {
                    if legacy {
                        old.push(us)
                    } else {
                        new.push(us)
                    }
                }
            }
        }
        let key = size.to_string();
        report[&key] = json!({"baseline":stats(old)});
        if compare {
            report[&key]["snapshot"] = stats(new);
        }
        if size == 5 && compare {
            for mode in ["disable", "enable"] {
                call("./new", &format!("metrics.{mode}"));
                let mut times = vec![];
                for _ in 0..1000 {
                    let start = Instant::now();
                    call("./new", "modules.list");
                    times.push(start.elapsed().as_micros() as u64);
                }
                let metrics = call("./new", "metrics.summary");
                assert_eq!(metrics["samples"], if mode == "enable" { 256 } else { 0 });
                report[&key][format!("modulesList_{mode}")] = stats(times);
            }
            call("./new", "metrics.disable");
        }
    }
    println!("{report}");
}
