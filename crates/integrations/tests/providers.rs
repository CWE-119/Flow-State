use flowstate_integrations::*;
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

#[test]
fn accounts_with_same_calendar_or_school_have_distinct_stable_ids() {
    for provider in [Provider::Google, Provider::Canvas] {
        let a = Connection {
            provider,
            base_url: "https://school.instructure.com".into(),
            ..Default::default()
        };
        let b = Connection {
            provider,
            base_url: a.base_url.clone(),
            ..Default::default()
        };
        assert_ne!(a.scope(), b.scope());
        let persisted: Connection =
            serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(a.scope(), persisted.scope());
        let data = if provider == Provider::Google {
            json!({"items":[{"id":"same","summary":"Exam","end":{"date":"2026-12-12"}}]})
        } else {
            json!([{"plannable_type":"assignment","plannable_id":7,"plannable_date":"2026-12-12T12:00:00Z","plannable":{"title":"Exam"}}])
        };
        let events = |c: &Connection| {
            fetch(
                c,
                "fixture",
                &mut fixture(vec![Page {
                    data: data.clone(),
                    link: None,
                }]),
            )
            .unwrap()
        };
        assert_ne!(events(&a)[0].id, events(&b)[0].id);
        assert_eq!(events(&a)[0].id, events(&persisted)[0].id);
    }
}
#[test]
fn legacy_profiles_keep_identity_and_canvas_requests_only_incomplete_items() {
    let mut value = serde_json::to_value(Connection {
        provider: Provider::Google,
        ..Default::default()
    })
    .unwrap();
    value.as_object_mut().unwrap().remove("profile_id");
    let legacy: Connection = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.scope(), "google:primary");
    let canvas = Connection {
        base_url: "https://school.instructure.com".into(),
        ..Default::default()
    };
    let mut t = fixture(vec![Page {
        data: json!([{"plannable_type":"assignment","plannable_id":1,"planner_override":{"marked_complete":true},"plannable_date":"2026-12-12T12:00:00Z","plannable":{"title":"Already done"}}]),
        link: None,
    }]);
    assert!(fetch(&canvas, "fixture", &mut t).unwrap().is_empty());
    assert!(t.urls[0].contains("filter=incomplete_items"));
}
