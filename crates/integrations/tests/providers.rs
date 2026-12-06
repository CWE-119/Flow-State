use focusflow_integrations::*;
use serde_json::json;
use std::collections::VecDeque;
use url::Url;
struct Fixture {
    pages: VecDeque<Page>,
    urls: Vec<String>,
}
impl Transport for Fixture {
    fn get(&mut self, url: &Url, headers: &[(String, String)]) -> anyhow::Result<Page> {
        assert!(
            headers
                .iter()
                .any(|(k, _)| k == "Authorization" || k == "X-Goog-Api-Key")
        );
        self.urls.push(url.to_string());
        self.pages
            .pop_front()
            .ok_or_else(|| anyhow::anyhow!("fixture exhausted"))
    }
}
fn fixture(pages: Vec<Page>) -> Fixture {
    Fixture {
        pages: pages.into(),
        urls: vec![],
    }
}
#[test]
fn google_all_day_exclusive_end_and_pagination() {
    let connection = Connection {
        name: "Calendar".into(),
        provider: Provider::Google,
        calendar_id: "course@example.com".into(),
        ..Default::default()
    };
    let mut transport = fixture(vec![
        Page {
            data: json!({"summary":"Course","items":[{"id":"a","summary":"Exam","end":{"date":"2026-12-10"}}],"nextPageToken":"next page"}),
            link: None,
        },
        Page {
            data: json!({"items":[{"id":"b","summary":"Lecture","end":{"dateTime":"2026-12-11T14:00:00+06:00"}},{"id":"c","status":"cancelled"}]}),
            link: None,
        },
    ]);
    let items = fetch(&connection, "fixture", &mut transport).unwrap();
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .any(|d| d.title == "Exam" && d.end == "2026-12-09")
    );
    assert!(transport.urls[1].contains("pageToken=next+page"));
}
#[test]
fn canvas_imports_student_items_and_refuses_cross_origin_pagination() {
    let connection = Connection {
        base_url: "https://school.instructure.com".into(),
        ..Default::default()
    };
    let data = json!([{"plannable_type":"assignment","plannable_id":7,"course_id":4,"context_name":"Engineering","plannable_date":"2026-12-10T12:00:00Z","html_url":"/courses/4/assignments/7","plannable":{"title":"Lab report"}}]);
    let mut good = fixture(vec![Page {
        data: data.clone(),
        link: None,
    }]);
    let items = fetch(&connection, "fixture", &mut good).unwrap();
    assert_eq!(items[0].title, "Lab report");
    assert_eq!(
        items[0].url.as_deref(),
        Some("https://school.instructure.com/courses/4/assignments/7")
    );
    let mut bad = fixture(vec![Page {
        data,
        link: Some("<https://evil.example/api/v1/planner/items>; rel=\"next\"".into()),
    }]);
    assert!(fetch(&connection, "fixture", &mut bad).is_err());
    assert_eq!(bad.urls.len(), 1);
}
#[test]
fn partial_failure_never_returns_a_partial_batch() {
    let c = Connection {
        provider: Provider::Google,
        ..Default::default()
    };
    let mut t = fixture(vec![Page {
        data: json!({"items":[],"nextPageToken":"again"}),
        link: None,
    }]);
    assert!(fetch(&c, "fixture", &mut t).is_err());
}
#[test]
fn credentials_are_not_in_serialized_settings() {
    let c = Connection {
        credential_env: "CALENDAR_TOKEN".into(),
        ..Default::default()
    };
    let text = serde_json::to_string(&c).unwrap();
    assert!(text.contains("CALENDAR_TOKEN"));
    assert!(!text.contains("access_token"));
}
