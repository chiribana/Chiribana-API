//! Read-only smoke test for the synthetic history in verify-discovery.py.
use chiribana_native::requests::{EventQuery, EventStatus, TaskQuery, TaskState};

fn main() {
    let query = EventQuery { event: Some("demo:ping".into()), limit: 2, ..Default::default() };
    let events = query.query().unwrap();
    assert_eq!(events.data.iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 4]);
    assert_eq!(events.gaps, ["events"]);
    let next = events.next_request().unwrap().query().unwrap();
    assert_eq!(next.data.iter().map(|r| r.seq).collect::<Vec<_>>(), [5, 6]);
    assert!(next.next_request().is_none() && next.gaps.is_empty());
    assert!(next.checkpoint.query().unwrap().data.is_empty());
    let confirmed = EventQuery { status: Some(EventStatus::Confirmed), ..query }.query().unwrap();
    assert_eq!(confirmed.data[0].seq, 4);
    assert_eq!(confirmed.checkpoint.since, 6);

    let tasks = TaskQuery { limit: 2, ..Default::default() }.query().unwrap();
    assert_eq!(tasks.data.iter().map(|t| t.id).collect::<Vec<_>>(), [5, 4]);
    assert!(tasks.gaps.is_empty());
    let older = tasks.next_request().unwrap().query().unwrap();
    assert_eq!(older.data.iter().map(|t| t.id).collect::<Vec<_>>(), [3, 1]);
    assert_eq!(older.gaps, ["tasks"]);
    assert!(older.next_request().is_none() && older.checkpoint.query().unwrap().data.is_empty());
    let timed =
        TaskQuery { state: Some(TaskState::TimedOut), ..Default::default() }.query().unwrap();
    assert_eq!(timed.data[0].id, 3);
    assert!(timed.data[0].result.is_none());
    println!("Rust paging passed");
}
