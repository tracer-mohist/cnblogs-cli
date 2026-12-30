//! Deterministic loopback HTTP integration tests for the `cnblogs` binary.
//!
//! Issue #35: write API category CRUD, tags, post CRUD, image upload,
//! auth headers, dry-run, and exit codes. No live network.

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

#[path = "common/mod.rs"]
mod common;

use std::sync::Arc;

use common::{
    BLOG_APP, CliCommand, LoopbackServer, MockResponse, OPENAPI_TOKEN, RequestHandler,
    ing_created_json, post_comments_json, post_list_json, tiny_png_bytes, user_info_json,
};

fn router(
    body_for: impl Fn(&common::CapturedRequest) -> MockResponse + Send + Sync + 'static,
) -> RequestHandler {
    Arc::new(body_for)
}

fn assert_pat(req: &common::CapturedRequest) {
    let expected = format!("Bearer {OPENAPI_TOKEN}");
    assert_eq!(
        req.header("authorization"),
        Some(expected.as_str()),
        "path {}",
        req.path
    );
    assert_eq!(
        req.header("authorization-type"),
        Some("pat"),
        "path {}",
        req.path
    );
}

fn categories_json() -> String {
    r#"{"categories":[{"categoryId":3,"title":"Rust","description":"rs","itemCount":4,"visible":true,"order":1,"parentId":null},{"categoryId":5,"title":"Empty","description":"","itemCount":0,"visible":true,"order":2,"parentId":null}]}"#
        .to_owned()
}

fn category_posts_json() -> String {
    r#"{"pageIndex":1,"pageSize":100,"postsCount":4,"postList":[{"id":11,"title":"a"},{"id":22,"title":"b"},{"id":33,"title":"c"},{"id":44,"title":"d"}]}"#
        .to_owned()
}

fn blog_post_json(title: &str, body: &str, is_draft: bool) -> String {
    blog_post_json_with_summaries(title, body, "", "", is_draft)
}

fn blog_post_json_with_summaries(
    title: &str,
    body: &str,
    description: &str,
    auto_desc: &str,
    is_draft: bool,
) -> String {
    format!(
        r#"{{"blogPost":{{"id":42,"title":"{title}","url":"https://example.test/p/42","description":"{description}","autoDesc":"{auto_desc}","postBody":"{body}","categoryIds":[3],"tags":["tag"],"siteCategoryId":null,"inSiteCandidate":false,"inSiteHome":false,"isMarkdown":true,"isDraft":{is_draft},"isPublished":{published},"accessPermission":0}},"myConfig":{{"canInSiteCandidate":false,"noSiteCandidateMsg":"","canInSiteHome":false,"noSiteHomeMsg":""}}}}"#,
        published = !is_draft
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_status_json_sends_bearer_and_prints_profile() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/users");
        assert_pat(req);
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;

    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    let value = out.stdout_json();
    assert_eq!(value["authenticated"], true);
    assert_eq!(value["token_source"], "env");
    assert_eq!(value["display_name"], "Ada");
    assert_eq!(value["blog_app"], BLOG_APP);
    assert_eq!(server.request_count(), 1);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_retries_transport_drop_then_succeeds() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let hits = Arc::new(AtomicUsize::new(0));
    let hit_count = Arc::clone(&hits);
    let server = LoopbackServer::start(router(move |req| {
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/users");
        assert_pat(req);
        if hit_count.fetch_add(1, Ordering::SeqCst) < 2 {
            return MockResponse::drop_connection();
        }
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;

    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    assert_eq!(out.stdout_json()["display_name"], "Ada");
    assert_eq!(
        server.request_count(),
        3,
        "two dropped GETs then one success"
    );
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn get_exhausted_transport_retries_exit_6() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/users");
        MockResponse::drop_connection()
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;

    assert_eq!(out.status, Some(6), "stderr={}", out.stderr);
    let err = &out.stderr_json()["error"];
    assert_eq!(err["code"], "io");
    let message = err["message"].as_str().unwrap_or("");
    assert!(message.contains("transport error"), "message={message:?}");
    assert!(message.contains("3 attempts"), "message={message:?}");
    assert_eq!(server.request_count(), 3);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn legacy_cache_fields_still_load() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.path, "/api/users");
        assert_eq!(req.header("authorization"), Some("Bearer file-token"));
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server.openapi_base)
        .legacy_cache()
        .run()
        .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    assert_eq!(out.stdout_json()["authenticated"], true);
    assert_eq!(out.stdout_json()["token_source"], "file");
    assert!(!out.stdout.contains("old-secret"));
    assert!(!out.stderr.contains("old-secret"));
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_and_show_comments_json() {
    let server = LoopbackServer::start(router(|req| {
        if req
            .path
            .starts_with(&format!("/api/blogs/{BLOG_APP}/posts"))
            && !req.path.contains("/comments")
        {
            return MockResponse::json(200, post_list_json());
        }
        if req.path.contains("/comments") {
            return MockResponse::json(200, post_comments_json());
        }
        MockResponse::json(404, r#"{"message":"unexpected"}"#)
    }))
    .await;

    let list = CliCommand::new(&["--json", "post", "list", BLOG_APP])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(list.status, Some(0), "stderr={}", list.stderr);
    assert_eq!(list.stdout_json()[0]["id"], 7);
    assert_eq!(list.stdout_json()[0]["title"], "Hello");

    let comments = CliCommand::new(&[
        "--json",
        "post",
        "show",
        "7",
        "--comments",
        "--name",
        BLOG_APP,
    ])
    .openapi_base(&server.openapi_base)
    .openapi_only()
    .run()
    .await;
    assert_eq!(comments.status, Some(0), "stderr={}", comments.stderr);
    assert_eq!(comments.stdout_json()[0]["id"], 9);
    assert_eq!(comments.stdout_json()[0]["body"], "nice");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_comment_list_and_create_json() {
    let server = LoopbackServer::start(router(|req| match req.method.as_str() {
        "GET" => MockResponse::json(200, post_comments_json()),
        "POST" => MockResponse::json(200, r#"{"Id":99}"#),
        _ => MockResponse::json(405, r#"{"message":"method"}"#),
    }))
    .await;

    let listed = CliCommand::new(&["--json", "post", "comment", "list", "7", "--name", BLOG_APP])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    assert_eq!(listed.stdout_json()[0]["id"], 9);

    let created = CliCommand::new(&[
        "--json", "post", "comment", "create", "7", "thanks", "--name", BLOG_APP,
    ])
    .openapi_base(&server.openapi_base)
    .openapi_only()
    .run()
    .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["id"], 99);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ing_create_is_private_and_delete_yes_json() {
    let server = LoopbackServer::start(router(|req| {
        match (req.method.as_str(), req.path.as_str()) {
            ("POST", path) if path == "/api/statuses/" || path == "/api/statuses" => {
                let body: serde_json::Value =
                    serde_json::from_slice(&req.body).expect("ing create body json");
                assert_eq!(body["isPrivate"], true);
                MockResponse::json(200, ing_created_json())
            }
            ("DELETE", path) if path.ends_with("/statuses/55") => MockResponse::text(200, ""),
            _ => MockResponse::json(404, r#"{"message":"unexpected path"}"#),
        }
    }))
    .await;

    let created = CliCommand::new(&["--json", "ing", "create", "hi", "--is-private"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["id"], 55);

    let deleted = CliCommand::new(&["--json", "ing", "delete", "55", "--yes"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(deleted.status, Some(0), "stderr={}", deleted.stderr);
    assert_eq!(deleted.stdout_json()["deleted"], true);
    server.shutdown().await;
}

fn category_crud_router(req: &common::CapturedRequest) -> MockResponse {
    assert_pat(req);
    let path = req.path.split('?').next().unwrap_or(req.path.as_str());
    match (req.method.as_str(), path) {
        ("GET", "/write/v2/blog-category-types/1/categories") => {
            MockResponse::json(200, categories_json())
        }
        ("GET", "/write/category/site") => {
            MockResponse::json(200, r#"[{"id":8,"title":"Programming","parentId":0}]"#)
        }
        ("POST", "/write/category/blog/1") => {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            assert_eq!(body["title"], "Rust");
            assert_eq!(body["visible"], false);
            assert_eq!(body["description"], "notes");
            MockResponse::json(200, r#"{"categoryId":9,"title":"Rust"}"#)
        }
        ("PUT", "/write/category/blog/3") => {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            assert_eq!(body["categoryId"], 3);
            assert_eq!(body["title"], "New");
            assert_eq!(body["description"], "rs");
            assert_eq!(body["itemCount"], 4);
            assert_eq!(body["visible"], true);
            assert_eq!(body["order"], 1);
            assert!(
                body.get("parentId").is_none(),
                "title-only update must omit parentId"
            );
            MockResponse::text(200, "")
        }
        ("DELETE", "/write/category/blog/1/3" | "/write/category/blog/1/5") => {
            MockResponse::text(200, "")
        }
        ("GET", "/write/posts/list") => {
            assert!(
                req.path.contains("cid=3") || req.path.contains("cid=5"),
                "{}",
                req.path
            );
            if req.path.contains("cid=5") {
                MockResponse::json(
                    200,
                    r#"{"pageIndex":1,"pageSize":100,"postsCount":0,"postList":[]}"#,
                )
            } else {
                MockResponse::json(200, category_posts_json())
            }
        }
        ("GET", "/write/tags/list") => MockResponse::json(
            200,
            r#"[{"id":1,"name":"cli","useCount":5,"privateUseCount":1,"createTime":"2026-01-02T03:04:05","isPreset":false,"order":2}]"#,
        ),
        _ => MockResponse::json(404, format!(r#"{{"message":"unexpected {}"}}"#, req.path)),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn category_crud_tag_list_and_site_send_pat() {
    let server = LoopbackServer::start(router(category_crud_router)).await;
    let base = server.write_api_base.clone();

    let listed = CliCommand::new(&["--json", "category", "list"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    assert_eq!(listed.stdout_json()[0]["category_id"], 3);
    assert_eq!(listed.stdout_json()[0]["title"], "Rust");
    assert_eq!(listed.stdout_json()[0]["item_count"], 4);
    assert!(listed.stdout_json()[0].get("parent_id").is_some());
    assert!(listed.stdout_json()[0]["parent_id"].is_null());

    let site = CliCommand::new(&["--json", "category", "list", "--site"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(site.status, Some(0), "stderr={}", site.stderr);
    assert_eq!(site.stdout_json()[0]["id"], 8);
    assert_eq!(site.stdout_json()[0]["title"], "Programming");

    let created = CliCommand::new(&[
        "--json",
        "category",
        "create",
        "Rust",
        "--description",
        "notes",
        "--hidden",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["category_id"], 9);
    assert_eq!(created.stdout_json()["visible"], false);

    let updated = CliCommand::new(&["--json", "category", "update", "3", "--title", "New"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(updated.status, Some(0), "stderr={}", updated.stderr);
    assert_eq!(updated.stdout_json()["category_id"], 3);
    assert_eq!(updated.stdout_json()["title"], "New");
    assert_eq!(updated.stdout_json()["item_count"], 4);

    let deleted = CliCommand::new(&["--json", "category", "delete", "5", "--yes"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(deleted.status, Some(0), "stderr={}", deleted.stderr);
    assert_eq!(deleted.stdout_json()["deleted"], true);
    assert_eq!(deleted.stdout_json()["id"], 5);
    assert!(
        server
            .requests()
            .iter()
            .any(|req| req.method == "DELETE" && req.path == "/write/category/blog/1/5"),
        "expected DELETE /write/category/blog/1/5"
    );

    let tags = CliCommand::new(&["--json", "tag", "list"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(tags.status, Some(0), "stderr={}", tags.stderr);
    assert_eq!(tags.stdout_json()[0]["id"], 1);
    assert_eq!(tags.stdout_json()[0]["name"], "cli");
    assert_eq!(tags.stdout_json()[0]["use_count"], 5);
    assert_eq!(tags.stdout_json()[0]["private_use_count"], 1);

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[expect(
    clippy::too_many_lines,
    reason = "single loopback covers create/update/dry-run/validation paths together"
)]
async fn category_parent_id_create_update_and_validation() {
    let nested = r#"{
        "categories":[
            {
                "categoryId":1,"title":"Dev","description":"root","itemCount":0,"visible":true,"order":1,"parentId":null,
                "children":[
                    {"categoryId":2,"title":"Rust","description":"child","itemCount":0,"visible":true,"order":1,"parentId":1,
                     "children":[{"categoryId":3,"title":"CLI","description":"","itemCount":0,"visible":true,"order":1,"parentId":2}]}
                ]
            }
        ]
    }"#;
    let server = LoopbackServer::start(router(move |req| {
        assert_pat(req);
        let path = req.path.split('?').next().unwrap_or(req.path.as_str());
        match (req.method.as_str(), path) {
            ("GET", "/write/v2/blog-category-types/1/categories") => {
                MockResponse::json(200, nested)
            }
            ("POST", "/write/category/blog/1") => {
                let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                assert_eq!(body["title"], "Under");
                assert_eq!(body["parentId"], 1);
                MockResponse::json(200, r#"{"categoryId":9,"title":"Under"}"#)
            }
            ("PUT", "/write/category/blog/2") => {
                let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                assert_eq!(body["categoryId"], 2);
                assert!(body["parentId"].is_null());
                MockResponse::text(200, "")
            }
            ("PUT", "/write/category/blog/3") => {
                let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                assert_eq!(body["parentId"], 1);
                MockResponse::text(200, "")
            }
            _ => MockResponse::json(404, format!(r#"{{"message":"unexpected {}"}}"#, req.path)),
        }
    }))
    .await;
    let base = server.write_api_base.clone();

    let create_dry = CliCommand::new(&[
        "--json",
        "category",
        "create",
        "Under",
        "--parent-id",
        "1",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(create_dry.status, Some(0), "stderr={}", create_dry.stderr);
    assert_eq!(create_dry.stdout_json()["dry_run"], true);
    assert_eq!(create_dry.stdout_json()["body"]["parentId"], 1);

    let create_bad = CliCommand::new(&[
        "--json",
        "category",
        "create",
        "Nope",
        "--parent-id",
        "99",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(create_bad.status, Some(2), "stderr={}", create_bad.stderr);
    assert!(
        create_bad.stderr.contains("not found"),
        "stderr={}",
        create_bad.stderr
    );

    let created = CliCommand::new(&["--json", "category", "create", "Under", "--parent-id", "1"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["category_id"], 9);
    assert_eq!(created.stdout_json()["parent_id"], 1);

    let update_dry = CliCommand::new(&[
        "--json",
        "category",
        "update",
        "3",
        "--parent-id",
        "1",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(update_dry.status, Some(0), "stderr={}", update_dry.stderr);
    assert_eq!(update_dry.stdout_json()["body"]["parentId"], 1);
    assert!(
        update_dry.stdout_json()["unchanged_fields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "title")
    );

    let clear_dry = CliCommand::new(&[
        "--json",
        "category",
        "update",
        "2",
        "--parent-id",
        "0",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(clear_dry.status, Some(0), "stderr={}", clear_dry.stderr);
    assert!(clear_dry.stdout_json()["body"]["parentId"].is_null());
    // Clearing to top-level does not need a list fetch.
    // (other cases above already GETted)

    let self_parent = CliCommand::new(&[
        "--json",
        "category",
        "update",
        "2",
        "--parent-id",
        "2",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(self_parent.status, Some(2), "stderr={}", self_parent.stderr);
    assert!(
        self_parent.stderr.contains("its own parent"),
        "stderr={}",
        self_parent.stderr
    );

    let descendant = CliCommand::new(&[
        "--json",
        "category",
        "update",
        "1",
        "--parent-id",
        "3",
        "--dry-run",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(descendant.status, Some(2), "stderr={}", descendant.stderr);
    assert!(
        descendant.stderr.contains("descendant"),
        "stderr={}",
        descendant.stderr
    );

    let cleared = CliCommand::new(&["--json", "category", "update", "2", "--parent-id", "0"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(cleared.status, Some(0), "stderr={}", cleared.stderr);
    assert!(cleared.stdout_json()["parent_id"].is_null());

    let moved = CliCommand::new(&["--json", "category", "update", "3", "--parent-id", "1"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(moved.status, Some(0), "stderr={}", moved.stderr);
    assert_eq!(moved.stdout_json()["parent_id"], 1);

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn category_list_json_flattens_nested_parents() {
    let nested = r#"{
        "categories":[
            {
                "categoryId":1,"title":"Dev","description":"root","itemCount":0,"visible":true,"order":1,"parentId":null,
                "children":[
                    {"categoryId":2,"title":"Rust","description":"child","itemCount":1,"visible":true,"order":1,"parentId":1}
                ]
            }
        ]
    }"#;
    let server = LoopbackServer::start(router(move |req| {
        assert_pat(req);
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/write/v2/blog-category-types/1/categories");
        MockResponse::json(200, nested)
    }))
    .await;

    let listed = CliCommand::new(&["--json", "category", "list"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    let rows = listed.stdout_json();
    assert_eq!(rows.as_array().map(Vec::len), Some(2));
    assert_eq!(rows[0]["category_id"], 1);
    assert!(rows[0]["parent_id"].is_null());
    assert_eq!(rows[1]["category_id"], 2);
    assert_eq!(rows[1]["parent_id"], 1);

    let human = CliCommand::new(&["category", "list"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(human.status, Some(0), "stderr={}", human.stderr);
    assert!(
        human.stdout.contains("Dev (1) [0 posts]"),
        "stdout={}",
        human.stdout
    );
    assert!(
        human.stdout.contains("  Rust (2) [1 posts]"),
        "stdout={}",
        human.stdout
    );

    server.shutdown().await;
}

fn category_delete_router(req: &common::CapturedRequest) -> MockResponse {
    assert_pat(req);
    let path = req.path.split('?').next().unwrap_or(req.path.as_str());
    match (req.method.as_str(), path) {
        ("GET", "/write/v2/blog-category-types/1/categories") => {
            MockResponse::json(200, categories_json())
        }
        ("GET", "/write/posts/list") => {
            assert!(
                req.path.contains("cid=3") || req.path.contains("cid=5"),
                "{}",
                req.path
            );
            if req.path.contains("cid=5") {
                MockResponse::json(
                    200,
                    r#"{"pageIndex":1,"pageSize":100,"postsCount":0,"postList":[]}"#,
                )
            } else {
                MockResponse::json(200, category_posts_json())
            }
        }
        ("DELETE", "/write/category/blog/1/3") => MockResponse::text(200, ""),
        ("DELETE", _) => MockResponse::json(500, r#"{"message":"unexpected delete"}"#),
        _ => MockResponse::json(404, format!(r#"{{"message":"unexpected {}"}}"#, req.path)),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn category_delete_dry_run_previews_posts_without_delete() {
    let server = LoopbackServer::start(router(category_delete_router)).await;

    let out = CliCommand::new(&["--json", "category", "delete", "3", "--dry-run"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_dry_run_ok(&out, "DELETE");
    let dry = out.stdout_json();
    let target = dry["target"].as_str().unwrap();
    assert!(
        target.ends_with("/category/blog/1/3"),
        "dry-run target must use type/id path, got {target}"
    );
    let body = &dry["body"];
    assert_eq!(body["id"], 3);
    assert_eq!(body["title"], "Rust");
    assert_eq!(body["item_count"], 4);
    assert_eq!(body["post_ids"][0], 11);
    assert_eq!(body["post_ids"][3], 44);
    assert_eq!(body["non_empty"], true);
    assert_eq!(body["requires_force"], true);

    let methods: Vec<_> = server
        .requests()
        .into_iter()
        .map(|req| req.method)
        .collect();
    assert!(methods.iter().all(|m| m == "GET"), "{methods:?}");
    assert!(!methods.iter().any(|m| m == "DELETE"), "{methods:?}");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn category_delete_refuses_non_empty_without_force() {
    let server = LoopbackServer::start(router(category_delete_router)).await;
    let base = server.write_api_base.clone();

    let refused = CliCommand::new(&["--json", "category", "delete", "3", "--yes"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(refused.status, Some(2), "stderr={}", refused.stderr);
    assert_eq!(refused.stdout, "");
    assert_eq!(refused.stderr_json()["error"]["code"], "usage");
    assert!(
        refused.stderr.contains("item_count=4"),
        "stderr={}",
        refused.stderr
    );
    assert!(
        refused.stderr.contains("post_ids=[11, 22, 33, 44]"),
        "stderr={}",
        refused.stderr
    );

    let forced = CliCommand::new(&["--json", "category", "delete", "3", "--yes", "--force"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(forced.status, Some(0), "stderr={}", forced.stderr);
    assert_eq!(forced.stdout_json()["deleted"], true);
    assert_eq!(forced.stdout_json()["id"], 3);
    let deletes: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|req| req.method == "DELETE")
        .map(|req| req.path)
        .collect();
    assert_eq!(deletes, vec!["/write/category/blog/1/3".to_owned()]);
    server.shutdown().await;
}

fn write_post_mock(req: &common::CapturedRequest) -> MockResponse {
    assert_pat(req);
    let path = req.path.clone();
    if path.starts_with("/write/posts/list") {
        assert!(path.contains("t=1"), "{path}");
        assert!(path.contains("s=5") || path.contains("s=10"), "{path}");
        if path.contains("search=") {
            assert!(path.contains("search=rust"), "{path}");
        }
        if path.contains("cid=") {
            assert!(path.contains("cid=3"), "{path}");
        }
        return MockResponse::json(
            200,
            r#"{"pageIndex":1,"pageSize":5,"postsCount":1,"postList":[{"id":42,"title":"Draft","url":"https://example.test/p/42","isDraft":true,"isPublished":false,"isMarkdown":true,"accessPermission":0,"viewCount":2,"datePublished":"2026-01-22T18:35:49"}]}"#,
        );
    }
    if req.method == "GET" && path == "/write/posts/42" {
        return MockResponse::json(200, blog_post_json("Old", "keep-me", true));
    }
    if req.method == "GET" && path == "/write/posts/7" {
        return MockResponse::json(
            200,
            blog_post_json_with_summaries(
                "Full",
                "# Body",
                "Public summary",
                "Auto excerpt unused when description set",
                false,
            ),
        );
    }
    if req.method == "GET" && path == "/write/posts/8" {
        return MockResponse::json(
            200,
            blog_post_json_with_summaries(
                "EmptyDesc",
                "# Body",
                "",
                "Server auto summary for public list",
                false,
            ),
        );
    }
    if req.method == "GET" && path == "/write/v2/blog-category-types/1/categories" {
        return MockResponse::json(200, categories_json());
    }
    if req.method == "POST" && path == "/write/posts" {
        let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
        assert_eq!(body["isMarkdown"], true);
        assert_eq!(body["postType"], 1);
        if body["id"] == -1 {
            assert_eq!(body["isDraft"], true);
            assert!(body["postBody"].as_str().unwrap().contains("body"));
            assert_eq!(body["title"], "from-stdin");
            assert_eq!(body["categoryIds"], serde_json::json!([3]));
            if let Some(description) = body.get("description") {
                assert!(description.is_string(), "{description}");
            }
            return MockResponse::json(200, r#"{"id":88,"title":"from-stdin"}"#);
        }
        assert_eq!(body["id"], 42);
        return MockResponse::json(200, r#"{"id":42}"#);
    }
    if req.method == "DELETE" && path == "/write/posts/88" {
        return MockResponse::text(200, "");
    }
    MockResponse::json(404, format!(r#"{{"message":"unexpected {path}"}}"#))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_search_and_show_full() {
    let server = LoopbackServer::start(router(write_post_mock)).await;
    let base = server.write_api_base.clone();
    let listed = CliCommand::new(&[
        "--json",
        "post",
        "list",
        "--include-drafts",
        "--page-size",
        "5",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    assert_eq!(listed.stdout_json()["items"][0]["id"], 42);
    assert_eq!(listed.stdout_json()["items"][0]["is_draft"], true);
    assert_eq!(listed.stdout_json()["total_count"], 1);
    // Default write list stays compatible: no taxonomy keys (#59).
    assert!(
        listed.stdout_json()["items"][0]
            .get("category_ids")
            .is_none()
    );
    assert!(listed.stdout_json()["items"][0].get("tags").is_none());

    let searched = CliCommand::new(&[
        "--json",
        "post",
        "list",
        "--search",
        "rust",
        "--category-id",
        "3",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(searched.status, Some(0), "stderr={}", searched.stderr);

    let shown = CliCommand::new(&["--json", "post", "show", "7", "--full"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(shown.status, Some(0), "stderr={}", shown.stderr);
    assert_eq!(shown.stdout_json()["title"], "Full");
    assert_eq!(shown.stdout_json()["description"], "Public summary");
    assert_eq!(
        shown.stdout_json()["auto_description"],
        "Auto excerpt unused when description set"
    );
    assert_eq!(shown.stdout_json()["post_body"], "# Body");
    assert_eq!(shown.stdout_json()["is_markdown"], true);
    assert_eq!(shown.stdout_json()["category_ids"][0], 3);
    assert_eq!(shown.stdout_json()["tags"][0], "tag");
    assert_eq!(shown.stdout_json()["is_draft"], false);
    assert_eq!(shown.stdout_json()["in_site_candidate"], false);

    let empty_desc = CliCommand::new(&["--json", "post", "show", "8", "--full"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(empty_desc.status, Some(0), "stderr={}", empty_desc.stderr);
    assert_eq!(empty_desc.stdout_json()["description"], "");
    assert_eq!(
        empty_desc.stdout_json()["auto_description"],
        "Server auto summary for public list"
    );
    server.shutdown().await;
}

/// `--with-taxonomies` fills `category_ids` / `tags` from `GET /posts/{id}` (#59).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_with_taxonomies_matches_show_full() {
    let server = LoopbackServer::start(router(write_post_mock)).await;
    let base = server.write_api_base.clone();

    let listed = CliCommand::new(&[
        "--json",
        "post",
        "list",
        "--include-drafts",
        "--with-taxonomies",
        "--page-size",
        "5",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    let item = &listed.stdout_json()["items"][0];
    assert_eq!(item["id"], 42);
    assert_eq!(item["category_ids"][0], 3);
    assert_eq!(item["tags"][0], "tag");

    let shown = CliCommand::new(&["--json", "post", "show", "42", "--full"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(shown.status, Some(0), "stderr={}", shown.stderr);
    assert_eq!(item["category_ids"], shown.stdout_json()["category_ids"]);
    assert_eq!(item["tags"], shown.stdout_json()["tags"]);

    let mixed = CliCommand::new(&["--json", "post", "list", "someone", "--with-taxonomies"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(mixed.status, Some(2), "stderr={}", mixed.stderr);
    assert!(
        mixed.stderr.contains("--with-taxonomies"),
        "stderr={}",
        mixed.stderr
    );

    server.shutdown().await;
}

fn query_u64(path: &str, key: &str) -> Option<u64> {
    let query = path.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.parse().ok()).flatten()
    })
}

const WRITE_LIST_TOTAL: u64 = 106;

fn wraparound_write_list_mock(req: &common::CapturedRequest) -> MockResponse {
    assert_pat(req);
    assert!(
        req.path.starts_with("/write/posts/list"),
        "path {}",
        req.path
    );
    assert_eq!(query_u64(&req.path, "t"), Some(1), "{}", req.path);
    let requested = query_u64(&req.path, "p").unwrap_or(1);
    let page_size = query_u64(&req.path, "s").unwrap_or(100);
    let last_page = WRITE_LIST_TOTAL.div_ceil(page_size);
    // Mimic production wraparound: any page past the last returns page 1.
    let page_index = if requested > last_page { 1 } else { requested };
    let item_count = if page_index == last_page && !WRITE_LIST_TOTAL.is_multiple_of(page_size) {
        WRITE_LIST_TOTAL % page_size
    } else {
        page_size
    };
    let items: Vec<String> = (1..=item_count)
        .map(|n| {
            format!(
                r#"{{"id":{n},"title":"Post {n}","url":"https://example.test/p/{n}","isDraft":false,"isPublished":true,"isMarkdown":true,"accessPermission":0,"viewCount":1,"datePublished":"2026-01-02T03:04:05"}}"#
            )
        })
        .collect();
    MockResponse::json(
        200,
        format!(
            r#"{{"pageIndex":{page_index},"pageSize":{page_size},"postsCount":{WRITE_LIST_TOTAL},"postList":[{}]}}"#,
            items.join(",")
        ),
    )
}

async fn assert_write_list_page(
    base: &str,
    page_size: &str,
    page_index: &str,
    expect_index: u64,
    expect_len: usize,
) {
    let out = CliCommand::new(&[
        "--json",
        "post",
        "list",
        "--include-drafts",
        "--page-size",
        page_size,
        "--page-index",
        page_index,
    ])
    .write_api_base(base)
    .run()
    .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    let value = out.stdout_json();
    assert_eq!(value["page_index"], expect_index);
    assert_eq!(value["total_count"], WRITE_LIST_TOTAL);
    assert_eq!(value["items"].as_array().unwrap().len(), expect_len);
}

/// Write API `GET /posts/list` wraps past the last page to page 1 (#58).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_include_drafts_past_last_page_is_empty() {
    let server = LoopbackServer::start(router(wraparound_write_list_mock)).await;
    let base = server.write_api_base.clone();

    assert_write_list_page(&base, "100", "1", 1, 100).await;
    assert_write_list_page(&base, "100", "2", 2, 6).await;
    assert_write_list_page(&base, "100", "3", 3, 0).await;
    assert_write_list_page(&base, "10", "12", 12, 0).await;

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_create_metadata_update_body_update_and_delete() {
    let server = LoopbackServer::start(router(write_post_mock)).await;
    let base = server.write_api_base.clone();
    let markdown = "---\ntitle: from-stdin\ncategories: [Rust]\n---\n\nbody\n";
    let created = CliCommand::new(&["--json", "post", "create", "-"])
        .write_api_base(&base)
        .stdin_str(markdown)
        .run()
        .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["id"], 88);
    assert_eq!(created.stdout_json()["published"], false);

    let before = server.request_count();
    let meta = CliCommand::new(&["--json", "post", "update", "42", "--title", "New"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(meta.status, Some(0), "stderr={}", meta.stderr);
    assert_eq!(meta.stdout_json()["id"], 42);
    assert_eq!(meta.stdout_json()["published"], false);
    let update_reqs: Vec<_> = server
        .requests()
        .into_iter()
        .skip(before)
        .filter(|req| req.method == "POST" && req.path == "/write/posts")
        .collect();
    assert_eq!(update_reqs.len(), 1);
    let saved: serde_json::Value = serde_json::from_slice(&update_reqs[0].body).unwrap();
    assert_eq!(saved["title"], "New");
    assert_eq!(saved["postBody"], "keep-me");
    assert_eq!(saved["isDraft"], true);
    assert_eq!(saved["id"], 42);
    assert_eq!(saved["inSiteCandidate"], false);

    let home = common::temp_home();
    let md = home.join("post.md");
    std::fs::write(&md, "---\ntitle: Rewritten\n---\n\nnew body\n").unwrap();
    let body_update = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        md.to_str().unwrap(),
        "--publish",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(body_update.status, Some(0), "stderr={}", body_update.stderr);
    assert_eq!(body_update.stdout_json()["published"], true);
    let posts: Vec<_> = server
        .requests()
        .into_iter()
        .filter(|req| req.method == "POST" && req.path == "/write/posts")
        .collect();
    let last = posts.last().unwrap();
    let rewritten: serde_json::Value = serde_json::from_slice(&last.body).unwrap();
    assert!(rewritten["postBody"].as_str().unwrap().contains("new body"));
    assert_eq!(rewritten["isDraft"], false);
    assert_eq!(rewritten["title"], "Rewritten");
    common::remove_home(&home);

    let deleted = CliCommand::new(&["--json", "post", "delete", "88", "--yes"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(deleted.status, Some(0), "stderr={}", deleted.stderr);
    assert_eq!(deleted.stdout_json()["deleted"], true);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn image_upload_is_multipart_with_pat() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/write/posts/body/images");
        assert_pat(req);
        let ctype = req.header("content-type").unwrap_or("");
        assert!(
            ctype
                .to_ascii_lowercase()
                .starts_with("multipart/form-data"),
            "{ctype}"
        );
        let raw = String::from_utf8_lossy(&req.body);
        let preview: String = raw.chars().take(400).collect();
        assert!(
            raw.contains("name=\"image\"") || raw.contains("name=image"),
            "len={} preview={preview:?}",
            req.body.len()
        );
        assert!(
            raw.contains("image.png"),
            "len={} preview={preview:?}",
            req.body.len()
        );
        MockResponse::json(200, r#""https://img.example/x.png""#)
    }))
    .await;

    let home = common::temp_home();
    let png = home.join("shot.png");
    std::fs::write(&png, tiny_png_bytes()).unwrap();
    let uploaded = CliCommand::new(&["--json", "image", "upload", png.to_str().unwrap()])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(uploaded.status, Some(0), "stderr={}", uploaded.stderr);
    assert_eq!(uploaded.stdout_json()["url"], "https://img.example/x.png");
    common::remove_home(&home);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn usage_exit_2_for_invalid_args_and_missing_yes() {
    let missing_yes = CliCommand::new(&["--json", "post", "delete", "1"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(missing_yes.status, Some(2));
    assert_eq!(missing_yes.stdout, "");
    assert_eq!(missing_yes.stderr_json()["error"]["code"], "usage");

    let category_yes = CliCommand::new(&["--json", "category", "delete", "3"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(category_yes.status, Some(2));
    assert_eq!(category_yes.stderr_json()["error"]["code"], "usage");

    let bad_id = CliCommand::new(&["--json", "ing", "delete", "0"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(bad_id.status, Some(2));
    assert_eq!(bad_id.stderr_json()["error"]["code"], "usage");

    let mixed = CliCommand::new(&["--json", "post", "list", BLOG_APP, "--include-drafts"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(mixed.status, Some(2), "stderr={}", mixed.stderr);
    assert_eq!(mixed.stderr_json()["error"]["code"], "usage");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_exit_3_missing_credentials_and_http_401_403() {
    let missing = CliCommand::new(&["--json", "category", "list"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(missing.status, Some(3), "stderr={}", missing.stderr);
    assert_eq!(missing.stdout, "");
    assert_eq!(missing.stderr_json()["error"]["code"], "auth");

    let server_401 = LoopbackServer::start(router(|req| {
        assert_pat(req);
        MockResponse::json(401, r#"{"message":"unauthorized"}"#)
    }))
    .await;
    let out_401 = CliCommand::new(&["--json", "category", "list"])
        .write_api_base(&server_401.write_api_base)
        .run()
        .await;
    assert_eq!(out_401.status, Some(3), "stderr={}", out_401.stderr);
    assert_eq!(out_401.stderr_json()["error"]["code"], "auth");
    server_401.shutdown().await;

    let server_403 = LoopbackServer::start(router(|_| {
        MockResponse::json(403, r#"{"message":"forbidden"}"#)
    }))
    .await;
    let out_403 = CliCommand::new(&["--json", "post", "list", BLOG_APP])
        .openapi_base(&server_403.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out_403.status, Some(3), "stderr={}", out_403.stderr);
    assert_eq!(out_403.stderr_json()["error"]["code"], "auth");
    server_403.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn not_found_exit_4_http_404() {
    let server = LoopbackServer::start(router(|_| {
        MockResponse::json(404, r#"{"message":"missing"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "show", "42", "--full"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(4), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "not_found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_exit_5_http_500() {
    let server =
        LoopbackServer::start(router(|_| MockResponse::json(500, r#"{"message":"boom"}"#))).await;
    let out = CliCommand::new(&["--json", "tag", "list"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(5), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "api");
    assert_eq!(out.stderr_json()["error"]["status"], 500);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn io_exit_6_missing_markdown_file() {
    let out = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "/no/such/cnblogs-markdown-file-xyz.md",
    ])
    .no_credentials()
    .run()
    .await;
    assert_eq!(out.status, Some(6), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "io");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn decode_exit_7_malformed_json() {
    let server = LoopbackServer::start(router(|_| MockResponse::json(200, "{not-json"))).await;
    let out = CliCommand::new(&["--json", "category", "list"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(7), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "decode");
    server.shutdown().await;
}

fn deny_all() -> RequestHandler {
    Arc::new(|_req: &common::CapturedRequest| {
        MockResponse::json(500, r#"{"message":"dry-run must not hit the network"}"#)
    })
}

fn assert_dry_run_ok(out: &common::CliOutput, method: &str) {
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    out.assert_no_secret_leak();
    let value = out.stdout_json();
    assert_eq!(value["dry_run"], true);
    assert_eq!(value["method"], method);
    assert!(!value.to_string().contains(OPENAPI_TOKEN));
}

fn assert_unchanged_fields(report: &serde_json::Value, expected: &[&str]) {
    let fields = report["unchanged_fields"]
        .as_array()
        .expect("unchanged_fields array");
    for field in expected {
        assert!(
            fields.iter().any(|item| item == field),
            "missing unchanged field {field}: {fields:?}"
        );
    }
    assert!(!report.to_string().contains(":\"unchanged\""));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dry_run_commands_make_zero_network_calls_and_redact_secrets() {
    let server = LoopbackServer::start(deny_all()).await;
    let write = server.write_api_base.clone();

    let ing_create =
        CliCommand::new(&["--json", "ing", "create", "hi", "--is-private", "--dry-run"])
            .openapi_base(&server.openapi_base)
            .run()
            .await;
    assert_dry_run_ok(&ing_create, "POST");

    let ing_delete = CliCommand::new(&["--json", "ing", "delete", "1", "--dry-run"])
        .openapi_base(&server.openapi_base)
        .run()
        .await;
    assert_dry_run_ok(&ing_delete, "DELETE");

    let comment = CliCommand::new(&[
        "--json",
        "post",
        "comment",
        "create",
        "1",
        "hi",
        "--name",
        BLOG_APP,
        "--dry-run",
    ])
    .openapi_base(&server.openapi_base)
    .run()
    .await;
    assert_dry_run_ok(&comment, "POST");

    let post_create = CliCommand::new(&["--json", "post", "create", "-", "--dry-run"])
        .write_api_base(&write)
        .stdin_str("---\ntitle: t\ncategories: [Rust]\n---\n\nbody\n")
        .run()
        .await;
    assert_dry_run_ok(&post_create, "POST");
    let created = post_create.stdout_json();
    assert!(created["target"].as_str().unwrap().contains("/posts"));
    assert_eq!(created["body"]["id"], -1);
    assert_eq!(created["body"]["isDraft"], true);
    assert_eq!(created["body"]["categoryNames"][0], "Rust");
    assert_eq!(created["body"]["description"], "");
    assert_eq!(created["body"]["inSiteCandidate"], false);
    assert!(!created.to_string().contains(OPENAPI_TOKEN));

    let post_update = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        "--title",
        "Only",
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&post_update, "POST");
    assert_eq!(post_update.stdout_json()["body"]["title"], "Only");
    assert!(
        post_update.stdout_json()["body"]
            .get("inSiteCandidate")
            .is_none()
    );

    let post_delete = CliCommand::new(&["--json", "post", "delete", "42", "--dry-run"])
        .write_api_base(&write)
        .run()
        .await;
    assert_dry_run_ok(&post_delete, "DELETE");
    assert_eq!(post_delete.stdout_json()["body"]["id"], 42);

    let cat = CliCommand::new(&["--json", "category", "create", "Rust", "--dry-run"])
        .write_api_base(&write)
        .run()
        .await;
    assert_dry_run_ok(&cat, "POST");
    assert_eq!(cat.stdout_json()["body"]["title"], "Rust");
    assert_eq!(cat.stdout_json()["body"]["visible"], true);

    // category delete --dry-run issues read-only GETs; covered separately.

    let home = common::temp_home();
    let png = home.join("x.png");
    std::fs::write(&png, tiny_png_bytes()).unwrap();
    let image = CliCommand::new(&[
        "--json",
        "image",
        "upload",
        png.to_str().unwrap(),
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&image, "POST");
    assert_eq!(image.stdout_json()["body"]["file_name"], "image.png");
    assert!(image.stdout_json()["body"].get("bits").is_none());
    common::remove_home(&home);

    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn candidate_dry_run_shows_write_fields_without_network() {
    let server = LoopbackServer::start(deny_all()).await;
    let write = server.write_api_base.clone();

    let created = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "-",
        "--publish",
        "--in-site-candidate",
        "--site-category-id",
        "12",
        "--dry-run",
    ])
    .write_api_base(&write)
    .stdin_str("---\ntitle: t\n---\n\nbody\n")
    .run()
    .await;
    assert_dry_run_ok(&created, "POST");
    assert_eq!(created.stdout_json()["body"]["inSiteCandidate"], true);
    assert_eq!(created.stdout_json()["body"]["siteCategoryId"], 12);
    assert_eq!(created.stdout_json()["body"]["isDraft"], false);

    let updated = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        "--in-site-candidate",
        "--site-category-id",
        "12",
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&updated, "POST");
    assert_eq!(updated.stdout_json()["body"]["inSiteCandidate"], true);
    assert_eq!(updated.stdout_json()["body"]["siteCategoryId"], 12);

    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_login_logout_dry_run_zero_network_and_no_credential_write() {
    let server = LoopbackServer::start(deny_all()).await;

    let login_dry = CliCommand::new(&["--json", "user", "login", "--dry-run"])
        .token("dry-run-login-secret")
        .openapi_base(&server.openapi_base)
        .retain_home()
        .run()
        .await;
    assert_dry_run_ok(&login_dry, "PUT");
    login_dry.assert_no_secret_value("dry-run-login-secret");
    assert_eq!(login_dry.stdout_json()["target"], "~/.cnblogs/token");
    assert_eq!(login_dry.stdout_json()["body"]["token"], "***");
    let login_home = login_dry.home.as_ref().expect("retained home");
    // Context::new may create an empty credential file; dry-run must not store the secret.
    let raw = std::fs::read_to_string(login_home.join(".cnblogs/token")).unwrap_or_default();
    assert!(
        !raw.contains("dry-run-login-secret"),
        "login --dry-run must not write the secret"
    );
    common::remove_home(login_home);

    let logout_home = common::temp_home();
    let cache_dir = logout_home.join(".cnblogs");
    std::fs::create_dir_all(&cache_dir).unwrap();
    let cache_file = cache_dir.join("token");
    std::fs::write(
        &cache_file,
        br#"{"id":1,"blog_id":2,"blog_app":"ada","username":"Ada","token":"keep-file-token"}"#,
    )
    .unwrap();
    let logout_dry = CliCommand::new(&["--json", "user", "logout", "--dry-run"])
        .home(logout_home.clone())
        .no_credentials()
        .retain_home()
        .run()
        .await;
    assert_dry_run_ok(&logout_dry, "DELETE");
    logout_dry.assert_no_secret_value("keep-file-token");
    let kept = std::fs::read_to_string(&cache_file).unwrap();
    assert!(
        kept.contains("keep-file-token"),
        "logout --dry-run must not clear the credential file"
    );
    common::remove_home(&logout_home);

    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn update_dry_run_lists_unchanged_fields_without_placeholders() {
    let server = LoopbackServer::start(deny_all()).await;
    let write = server.write_api_base.clone();

    let post_update = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        "--title",
        "Only",
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&post_update, "POST");
    let post_json = post_update.stdout_json();
    assert_eq!(post_json["body"]["title"], "Only");
    assert_eq!(post_json["body"]["id"], 42);
    assert!(post_json["body"].get("postBody").is_none());
    assert!(post_json["body"].get("isDraft").is_none());
    assert!(post_json["body"].get("categoryIds").is_none());
    assert!(post_json["body"].get("tags").is_none());
    assert_unchanged_fields(
        &post_json,
        &["postBody", "isDraft", "categoryIds", "tags", "description"],
    );

    let cat_update = CliCommand::new(&[
        "--json",
        "category",
        "update",
        "9",
        "--title",
        ".NET Core",
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&cat_update, "PUT");
    let cat_json = cat_update.stdout_json();
    assert_eq!(cat_json["body"]["categoryId"], 9);
    assert_eq!(cat_json["body"]["title"], ".NET Core");
    assert!(cat_json["body"].get("visible").is_none());
    assert!(cat_json["body"].get("order").is_none());
    assert!(cat_json["body"].get("itemCount").is_none());
    assert_unchanged_fields(
        &cat_json,
        &["description", "visible", "order", "parentId", "itemCount"],
    );

    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_description_dry_run_create_and_update() {
    let server = LoopbackServer::start(deny_all()).await;
    let write = server.write_api_base.clone();

    let created = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "-",
        "--description",
        "A summary",
        "--dry-run",
    ])
    .write_api_base(&write)
    .stdin_str("---\ntitle: with-desc\n---\n\nbody\n")
    .run()
    .await;
    assert_dry_run_ok(&created, "POST");
    assert_eq!(created.stdout_json()["body"]["description"], "A summary");

    let updated = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        "--description",
        "Updated summary",
        "--dry-run",
    ])
    .write_api_base(&write)
    .run()
    .await;
    assert_dry_run_ok(&updated, "POST");
    let report = updated.stdout_json();
    assert_eq!(report["body"]["description"], "Updated summary");
    assert!(report["body"].get("title").is_none());
    assert_unchanged_fields(
        &report,
        &["title", "postBody", "isDraft", "categoryIds", "tags"],
    );

    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_login_from_env_writes_cache_without_printing_secret() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/users");
        assert_eq!(
            req.header("authorization"),
            Some("Bearer env-login-secret-pat")
        );
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "login"])
        .token("env-login-secret-pat")
        .openapi_base(&server.openapi_base)
        .retain_home()
        .run()
        .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    out.assert_no_secret_value("env-login-secret-pat");
    let value = out.stdout_json();
    assert_eq!(value["display_name"], "Ada");
    assert!(!value.to_string().contains("env-login-secret-pat"));
    let home = out.home.as_ref().expect("retained home");
    let raw = std::fs::read_to_string(home.join(".cnblogs/token")).unwrap();
    assert!(raw.contains("env-login-secret-pat"));
    assert_eq!(server.request_count(), 1);
    common::remove_home(home);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_login_from_stdin_writes_cache_without_printing_secret() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.path, "/api/users");
        assert_eq!(
            req.header("authorization"),
            Some("Bearer stdin-login-secret-pat")
        );
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "login"])
        .no_credentials()
        .stdin_str("stdin-login-secret-pat\n")
        .openapi_base(&server.openapi_base)
        .retain_home()
        .run()
        .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    out.assert_no_secret_value("stdin-login-secret-pat");
    assert_eq!(out.stdout_json()["blog_app"], BLOG_APP);
    let home = out.home.as_ref().expect("retained home");
    let raw = std::fs::read_to_string(home.join(".cnblogs/token")).unwrap();
    assert!(raw.contains("stdin-login-secret-pat"));
    common::remove_home(home);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_login_rejects_argv_token() {
    // Positional PAT is no longer accepted; clap fails before login runs.
    // Clap may echo the unexpected argument in its usage text — that is why
    // secrets must not be placed on argv in the first place.
    let out = CliCommand::new(&["--json", "user", "login", "argv-secret-must-fail"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(out.status, Some(2), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "usage");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_token_requires_reveal_and_reveal_is_opt_in() {
    let denied = CliCommand::new(&["--json", "user", "token"])
        .token("reveal-secret-pat")
        .run()
        .await;
    assert_eq!(denied.status, Some(2), "stderr={}", denied.stderr);
    assert_eq!(denied.stdout, "");
    assert_eq!(denied.stderr_json()["error"]["code"], "usage");
    denied.assert_no_secret_value("reveal-secret-pat");

    let revealed = CliCommand::new(&["--json", "user", "token", "--reveal"])
        .token("reveal-secret-pat")
        .run()
        .await;
    assert_eq!(revealed.status, Some(0), "stderr={}", revealed.stderr);
    assert_eq!(revealed.stdout_json()["token"], "reveal-secret-pat");
    assert_eq!(revealed.stdout_json()["token_source"], "env");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_empty_body_is_not_found() {
    let server = LoopbackServer::start(router(|req| {
        assert_eq!(req.method, "GET");
        assert!(
            req.path.ends_with("/blogposts/42/body"),
            "path={}",
            req.path
        );
        MockResponse::text(200, "")
    }))
    .await;

    let out = CliCommand::new(&["--json", "post", "show", "42"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out.status, Some(4), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "not_found");
    assert_eq!(out.stderr_json()["error"]["message"], "post 42 not found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_500_stays_api_when_peer_says_present() {
    // Public OpenAPI 500 for an existing post must not become not_found.
    let server = LoopbackServer::start(router(|req| {
        if req.path.ends_with("/blogposts/42/body") {
            return MockResponse::json(500, r#"{"message":"Internal Server Error"}"#);
        }
        if req.path == "/write/posts/42" {
            return MockResponse::json(200, blog_post_json("Still here", "# Body", false));
        }
        MockResponse::json(500, r#"{"message":"unexpected path"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "show", "42"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(5), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "api");
    assert_eq!(out.stderr_json()["error"]["status"], 500);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_500_is_not_found_when_peer_confirms_absent() {
    let server = LoopbackServer::start(router(|req| {
        if req.path.ends_with("/blogposts/18314235/body") {
            return MockResponse::json(500, r#"{"message":"Internal Server Error"}"#);
        }
        if req.path == "/write/posts/18314235" {
            return MockResponse::json(404, r#"{"message":"Not Found"}"#);
        }
        MockResponse::json(500, r#"{"message":"unexpected path"}"#)
    }))
    .await;
    let public = CliCommand::new(&["--json", "post", "show", "18314235"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(public.status, Some(4), "stderr={}", public.stderr);
    assert_eq!(public.stdout, "");
    assert_eq!(public.stderr_json()["error"]["code"], "not_found");
    assert_eq!(
        public.stderr_json()["error"]["message"],
        "post 18314235 not found"
    );

    let full = CliCommand::new(&["--json", "post", "show", "18314235", "--full"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(full.status, Some(4), "stderr={}", full.stderr);
    assert_eq!(full.stdout, "");
    assert_eq!(full.stderr_json()["error"]["code"], "not_found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_oversized_id_is_usage() {
    let out = CliCommand::new(&["--json", "post", "show", "99999999999"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(out.status, Some(2), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "usage");
    assert!(
        out.stderr_json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("exceeds the maximum supported value"),
        "message={}",
        out.stderr_json()["error"]["message"]
    );

    let full = CliCommand::new(&["--json", "post", "show", "99999999999", "--full"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(full.status, Some(2), "stderr={}", full.stderr);
    assert_eq!(full.stderr_json()["error"]["code"], "usage");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_http_400_is_not_found() {
    let server = LoopbackServer::start(router(|req| {
        if req.path.ends_with("/blogposts/99/body") {
            return MockResponse::json(400, r#"{"message":"Bad Request"}"#);
        }
        if req.path == "/write/posts/99" {
            return MockResponse::json(400, r#"{"message":"Bad Request"}"#);
        }
        MockResponse::json(500, r#"{"message":"unexpected path"}"#)
    }))
    .await;
    let public = CliCommand::new(&["--json", "post", "show", "99"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(public.status, Some(4), "stderr={}", public.stderr);
    assert_eq!(public.stderr_json()["error"]["code"], "not_found");

    let full = CliCommand::new(&["--json", "post", "show", "99", "--full"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(full.status, Some(4), "stderr={}", full.stderr);
    assert_eq!(full.stderr_json()["error"]["code"], "not_found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_existing_post_both_modes() {
    let openapi = LoopbackServer::start(router(|req| {
        assert!(
            req.path.ends_with("/blogposts/42/body"),
            "path={}",
            req.path
        );
        MockResponse::json(200, r#""<p>Hello</p>""#)
    }))
    .await;
    let public = CliCommand::new(&["--json", "post", "show", "42"])
        .openapi_base(&openapi.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(public.status, Some(0), "stderr={}", public.stderr);
    assert_eq!(public.stdout_json()["id"], 42);
    assert!(
        public.stdout_json()["markdown"]
            .as_str()
            .unwrap()
            .contains("Hello"),
        "markdown={}",
        public.stdout_json()["markdown"]
    );
    openapi.shutdown().await;

    let write = LoopbackServer::start(router(|req| {
        assert_eq!(req.path, "/write/posts/42");
        MockResponse::json(200, blog_post_json("Title", "# Body", false))
    }))
    .await;
    let full = CliCommand::new(&["--json", "post", "show", "42", "--full"])
        .write_api_base(&write.write_api_base)
        .run()
        .await;
    assert_eq!(full.status, Some(0), "stderr={}", full.stderr);
    assert_eq!(full.stdout_json()["id"], 42);
    assert_eq!(full.stdout_json()["title"], "Title");
    assert_eq!(full.stdout_json()["post_body"], "# Body");
    write.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_full_non_json_stays_decode_when_peer_present() {
    let server = LoopbackServer::start(router(|req| {
        if req.path == "/write/posts/7" {
            return MockResponse::text(200, "undefined");
        }
        if req.path.ends_with("/blogposts/7/body") {
            return MockResponse::json(200, r#""<p>Hi</p>""#);
        }
        MockResponse::json(500, r#"{"message":"unexpected path"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "show", "7", "--full"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(7), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "decode");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_full_non_json_is_not_found_when_peer_absent() {
    let server = LoopbackServer::start(router(|req| {
        if req.path == "/write/posts/7" {
            return MockResponse::text(200, "undefined");
        }
        if req.path.ends_with("/blogposts/7/body") {
            return MockResponse::text(200, "");
        }
        MockResponse::json(500, r#"{"message":"unexpected path"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "show", "7", "--full"])
        .openapi_base(&server.openapi_base)
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(4), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "not_found");
    assert_eq!(out.stderr_json()["error"]["message"], "post 7 not found");
    server.shutdown().await;
}

fn published_candidate_post_json(submitted: bool, can_submit: bool, reason: &str) -> String {
    format!(
        r#"{{"blogPost":{{"id":42,"title":"Live","url":"https://example.test/p/42","description":"","autoDesc":"","postBody":"keep-me","categoryIds":[3],"tags":["tag"],"siteCategoryId":null,"inSiteCandidate":{submitted},"inSiteHome":false,"isMarkdown":true,"isDraft":false,"isPublished":true,"accessPermission":0}},"myConfig":{{"canInSiteCandidate":{can_submit},"noSiteCandidateMsg":"{reason}","canInSiteHome":false,"noSiteHomeMsg":""}}}}"#
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_update_submits_homepage_candidate_and_show_full_reports_state() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let submitted = Arc::new(AtomicBool::new(false));
    let submitted_flag = Arc::clone(&submitted);
    let server = LoopbackServer::start(router(move |req| {
        assert_pat(req);
        let path = req.path.split('?').next().unwrap_or(req.path.as_str());
        if req.method == "GET" && path == "/write/posts/42" {
            return MockResponse::json(
                200,
                published_candidate_post_json(submitted_flag.load(Ordering::SeqCst), true, ""),
            );
        }
        if req.method == "POST" && path == "/write/posts" {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            assert_eq!(body["id"], 42);
            assert_eq!(body["inSiteCandidate"], true);
            assert_eq!(body["inSiteHome"], false);
            assert_eq!(body["siteCategoryId"], 12);
            assert_eq!(body["isDraft"], false);
            submitted_flag.store(true, Ordering::SeqCst);
            return MockResponse::json(200, r#"{"id":42}"#);
        }
        MockResponse::json(404, format!(r#"{{"message":"unexpected {path}"}}"#))
    }))
    .await;
    let base = server.write_api_base.clone();

    let updated = CliCommand::new(&[
        "--json",
        "post",
        "update",
        "42",
        "--in-site-candidate",
        "--site-category-id",
        "12",
    ])
    .write_api_base(&base)
    .run()
    .await;
    assert_eq!(updated.status, Some(0), "stderr={}", updated.stderr);
    assert_eq!(updated.stdout_json()["id"], 42);
    assert_eq!(updated.stdout_json()["published"], true);

    let shown = CliCommand::new(&["--json", "post", "show", "42", "--full"])
        .write_api_base(&base)
        .run()
        .await;
    assert_eq!(shown.status, Some(0), "stderr={}", shown.stderr);
    assert_eq!(shown.stdout_json()["in_site_candidate"], true);
    assert_eq!(
        shown.stdout_json()["my_config"]["can_in_site_candidate"],
        true
    );

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_update_candidate_refusal_includes_server_reason() {
    let server = LoopbackServer::start(router(|req| {
        assert_pat(req);
        let path = req.path.split('?').next().unwrap_or(req.path.as_str());
        if req.method == "GET" && path == "/write/posts/42" {
            return MockResponse::json(
                200,
                published_candidate_post_json(false, false, "too old for candidate"),
            );
        }
        MockResponse::json(500, r#"{"message":"candidate refusal must not write"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "update", "42", "--in-site-candidate"])
        .write_api_base(&server.write_api_base)
        .run()
        .await;
    assert_eq!(out.status, Some(5), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "api");
    assert_eq!(
        out.stderr_json()["error"]["message"],
        "too old for candidate"
    );
    assert!(
        server.requests().iter().all(|req| req.method != "POST"),
        "refusal must not POST"
    );
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_create_candidate_requires_publish() {
    let server = LoopbackServer::start(deny_all()).await;
    let out = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "-",
        "--in-site-candidate",
        "--dry-run",
    ])
    .write_api_base(&server.write_api_base)
    .stdin_str("---\ntitle: t\n---\n\nbody\n")
    .run()
    .await;
    assert_eq!(out.status, Some(2), "stderr={}", out.stderr);
    assert!(out.stderr.contains("published"), "stderr={}", out.stderr);
    assert_eq!(server.request_count(), 0);
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_create_publish_candidate_verifies_submitted_state() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let submitted = Arc::new(AtomicBool::new(false));
    let submitted_flag = Arc::clone(&submitted);
    let server = LoopbackServer::start(router(move |req| {
        assert_pat(req);
        let path = req.path.split('?').next().unwrap_or(req.path.as_str());
        if req.method == "POST" && path == "/write/posts" {
            let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
            assert_eq!(body["id"], -1);
            assert_eq!(body["inSiteCandidate"], true);
            assert_eq!(body["isDraft"], false);
            submitted_flag.store(true, Ordering::SeqCst);
            return MockResponse::json(200, r#"{"id":88}"#);
        }
        if req.method == "GET" && path == "/write/posts/88" {
            let submitted_now = submitted_flag.load(Ordering::SeqCst);
            return MockResponse::json(
                200,
                format!(
                    r#"{{"blogPost":{{"id":88,"title":"t","url":"","description":"","autoDesc":"","postBody":"body","categoryIds":[],"tags":[],"inSiteCandidate":{submitted_now},"isMarkdown":true,"isDraft":false,"isPublished":true,"accessPermission":0}},"myConfig":{{"canInSiteCandidate":true,"noSiteCandidateMsg":"","canInSiteHome":false,"noSiteHomeMsg":""}}}}"#
                ),
            );
        }
        MockResponse::json(404, format!(r#"{{"message":"unexpected {path}"}}"#))
    }))
    .await;
    let created = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "-",
        "--publish",
        "--in-site-candidate",
    ])
    .write_api_base(&server.write_api_base)
    .stdin_str("---\ntitle: t\n---\n\nbody\n")
    .run()
    .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["id"], 88);
    assert_eq!(created.stdout_json()["published"], true);
    server.shutdown().await;
}
