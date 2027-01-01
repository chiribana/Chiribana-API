// One test process, one isolated event store.
use chiribana_core::{events, registry::Registry};
use serde_json::json;
use std::fs;
#[test]
fn event_transactions_and_dispatch() {
    let root = std::env::temp_dir().join(format!("chiribana-queue-{}", std::process::id()));
    let dir = root.join("sample");
    fs::create_dir_all(dir.join("bin")).unwrap();
    std::env::set_var("CHIRIBANA_EVENTS_FILE", root.join("events.json"));
    fs::write(
        dir.join("chiribana.json"),
        json!({"api":1,"id":"sample","events":{"emits":["sample:change","sample:extra"]}})
            .to_string(),
    )
    .unwrap();
    let r = Registry::load(&root).unwrap();
    let event = json!({"event":"sample:change","idempotencyKey":"x"});
    assert!(events::append_provider_events(
        &r,
        "sample",
        &json!([event,{"event":"sample:unknown"}])
    )
    .is_err());
    assert_eq!(events::queue(0).unwrap()["events"], json!([]));
    assert!(events::append_provider_events(&r, "sample", &json!(vec![event.clone(); 65])).is_err());
    assert!(events::emit_with_key(
        &r,
        "sample",
        "sample:change",
        json!({}),
        Some(&"x".repeat(129))
    )
    .is_err());
    events::append_provider_events(&r, "sample", &json!([event, event])).unwrap();
    assert_eq!(events::queue(0).unwrap()["events"].as_array().unwrap().len(), 1);
    assert!(events::acknowledge(1).is_err());
    events::retry(1).unwrap();
    events::dispatch(&r).unwrap();
    assert_eq!(events::acknowledge(1).unwrap()["confirmed"], true);
    assert!(events::retry(1).is_err());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| events::emit(&r, "sample", "sample:extra", json!({})).unwrap());
        }
    });
    assert_eq!(events::queue(1).unwrap()["events"].as_array().unwrap().len(), 8);
    #[cfg(unix)]
    {
        fs::write(dir.join("chiribana.json"),json!({"api":1,"id":"sample","provides":{"events":{"methods":["accept"]}},"events":{"emits":["sample:change","sample:extra"],"listens":["sample:change"]}}).to_string()).unwrap();
        fs::write(
            dir.join("bin/chiribana-provider"),
            r#"echo '{"apiVersion":1,"ok":true,"data":{},"events":[{"event":"sample:extra"}]}'"#,
        )
        .unwrap();
        let r = Registry::load(&root).unwrap();
        events::emit(&r, "sample", "sample:change", json!({})).unwrap();
        events::dispatch(&r).unwrap();
        assert_eq!(events::queue(10).unwrap()["events"][0]["event"], "sample:extra");
    }
    fs::remove_dir_all(root).unwrap();
}
