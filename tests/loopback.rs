//! Deterministic loopback HTTP / XML-RPC integration tests for the `cnblogs` binary.

#![expect(
    clippy::tests_outside_test_module,
    reason = "integration test crate root is the test module"
)]

#[path = "common/mod.rs"]
mod common;

use std::sync::Arc;

use common::{
    BLOG_APP, CliCommand, LoopbackServer, METAWEBLOG_TOKEN, MockResponse, OPENAPI_TOKEN,
    RequestHandler, ing_created_json, post_comments_json, post_list_json, tiny_png_bytes,
    user_info_json, xml_fault, xml_ok_array_of_posts, xml_ok_categories, xml_ok_get_post,
    xml_ok_media_url, xml_ok_string,
};

fn openapi_router(
    body_for: impl Fn(&common::CapturedRequest) -> MockResponse + Send + Sync + 'static,
) -> RequestHandler {
    Arc::new(body_for)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_status_json_sends_bearer_and_prints_profile() {
    let server = LoopbackServer::start(openapi_router(|req| {
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/api/users");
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
    assert!(value.get("metaweblog_username").is_none());

    let reqs = server.requests();
    assert_eq!(reqs.len(), 1);
    let expected_auth = format!("Bearer {OPENAPI_TOKEN}");
    assert_eq!(
        reqs[0].header("authorization"),
        Some(expected_auth.as_str())
    );
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_and_show_comments_json() {
    let server = LoopbackServer::start(openapi_router(|req| {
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
    let posts = list.stdout_json();
    assert_eq!(posts[0]["id"], 7);
    assert_eq!(posts[0]["title"], "Hello");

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
    let arr = comments.stdout_json();
    assert_eq!(arr[0]["id"], 9);
    assert_eq!(arr[0]["body"], "nice");

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_comment_list_and_create_json() {
    let server = LoopbackServer::start(openapi_router(|req| {
        assert!(req.path.ends_with("/comments") || req.path.contains("/comments"));
        match req.method.as_str() {
            "GET" => MockResponse::json(200, post_comments_json()),
            "POST" => {
                assert!(req.body_utf8().contains("\"body\""));
                MockResponse::json(200, r#"{"Id":99}"#)
            }
            _ => MockResponse::json(405, r#"{"message":"method"}"#),
        }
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
    let server = LoopbackServer::start(openapi_router(|req| {
        match (req.method.as_str(), req.path.as_str()) {
            ("POST", path) if path == "/api/statuses/" || path == "/api/statuses" => {
                let body: serde_json::Value =
                    serde_json::from_slice(&req.body).expect("ing create body json");
                assert_eq!(body["isPrivate"], true);
                assert_eq!(body["content"], "hi");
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
    assert_eq!(created.stdout_json()["is_private"], true);

    let deleted = CliCommand::new(&["--json", "ing", "delete", "55", "--yes"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(deleted.status, Some(0), "stderr={}", deleted.stderr);
    assert_eq!(deleted.stdout_json()["deleted"], true);
    assert_eq!(deleted.stdout_json()["id"], 55);

    server.shutdown().await;
}

fn xml_router(
    body_for: impl Fn(&common::CapturedRequest) -> MockResponse + Send + Sync + 'static,
) -> RequestHandler {
    Arc::new(body_for)
}

fn assert_method(req: &common::CapturedRequest, name: &str) {
    assert!(
        req.body_utf8()
            .contains(&format!("<methodName>{name}</methodName>")),
        "expected method {name} in {}",
        req.body_utf8()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_list_include_drafts_and_show_full_json() {
    let server = LoopbackServer::start(xml_router(|req| {
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, format!("/metaweblog/{BLOG_APP}"));
        if req.body_utf8().contains("getRecentPosts") {
            assert_method(req, "metaWeblog.getRecentPosts");
            return MockResponse::xml(200, xml_ok_array_of_posts());
        }
        if req.body_utf8().contains("getPost") {
            assert_method(req, "metaWeblog.getPost");
            return MockResponse::xml(200, xml_ok_get_post());
        }
        MockResponse::xml(500, xml_ok_string("unexpected"))
    }))
    .await;

    let listed = CliCommand::new(&[
        "--json",
        "post",
        "list",
        "--include-drafts",
        "--page-size",
        "5",
    ])
    .metaweblog_base(&server.metaweblog_base)
    .metaweblog_only()
    .run()
    .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    let posts = listed.stdout_json();
    assert_eq!(posts[0]["id"], 42);
    assert_eq!(posts[0]["published"], false);
    assert_eq!(posts[0]["title"], "Draft");

    let shown = CliCommand::new(&["--json", "post", "show", "42", "--full"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        .run()
        .await;
    assert_eq!(shown.status, Some(0), "stderr={}", shown.stderr);
    let full = shown.stdout_json();
    assert_eq!(full["id"], 42);
    assert_eq!(full["title"], "Full");
    assert_eq!(full["published"], true);
    assert!(full["markdown"].as_str().unwrap().contains("# Body"));

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_create_stdin_and_delete_json() {
    let server = LoopbackServer::start(xml_router(|req| {
        assert_eq!(req.path, format!("/metaweblog/{BLOG_APP}"));
        if req.body_utf8().contains("newPost") {
            assert_method(req, "metaWeblog.newPost");
            assert!(req.body_utf8().contains("from-stdin"));
            return MockResponse::xml(200, xml_ok_string("88"));
        }
        if req.body_utf8().contains("deletePost") {
            assert_method(req, "blogger.deletePost");
            return MockResponse::xml(200, xml_ok_string("true"));
        }
        MockResponse::xml(500, "unexpected")
    }))
    .await;

    let markdown = "---\ntitle: from-stdin\n---\n\nbody\n";
    let created = CliCommand::new(&["--json", "post", "create", "-"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        .stdin_str(markdown)
        .run()
        .await;
    assert_eq!(created.status, Some(0), "stderr={}", created.stderr);
    assert_eq!(created.stdout_json()["id"], 88);
    assert_eq!(created.stdout_json()["published"], false);

    let deleted = CliCommand::new(&["--json", "post", "delete", "88", "--yes"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        .run()
        .await;
    assert_eq!(deleted.status, Some(0), "stderr={}", deleted.stderr);
    assert_eq!(deleted.stdout_json()["deleted"], true);

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn category_list_and_image_upload_json() {
    let server = LoopbackServer::start(xml_router(|req| {
        assert_eq!(req.path, format!("/metaweblog/{BLOG_APP}"));
        if req.body_utf8().contains("getCategories") {
            assert_method(req, "metaWeblog.getCategories");
            return MockResponse::xml(200, xml_ok_categories());
        }
        if req.body_utf8().contains("newMediaObject") {
            assert_method(req, "metaWeblog.newMediaObject");
            return MockResponse::xml(200, xml_ok_media_url());
        }
        MockResponse::xml(500, "unexpected")
    }))
    .await;

    let cats = CliCommand::new(&["--json", "category", "list"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        .run()
        .await;
    assert_eq!(cats.status, Some(0), "stderr={}", cats.stderr);
    let arr = cats.stdout_json();
    assert_eq!(arr.as_array().unwrap().len(), 1);
    assert_eq!(arr[0]["title"], "Rust");

    let home = common::temp_home();
    let png_path = home.join("shot.png");
    std::fs::write(&png_path, tiny_png_bytes()).expect("write png");

    let uploaded = CliCommand::new(&["--json", "image", "upload", png_path.to_str().unwrap()])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        // Keep HOME so the png path remains valid for the child; CliCommand still
        // creates its own HOME unless we reuse via env — write under a path the
        // child can read: use absolute png path (already absolute under temp).
        .run()
        .await;
    assert_eq!(uploaded.status, Some(0), "stderr={}", uploaded.stderr);
    assert_eq!(uploaded.stdout_json()["url"], "https://img.example/x.png");

    common::remove_home(&home);
    server.shutdown().await;
}

fn router(
    body_for: impl Fn(&common::CapturedRequest) -> MockResponse + Send + Sync + 'static,
) -> RequestHandler {
    Arc::new(body_for)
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

    let bad_id = CliCommand::new(&["--json", "ing", "delete", "0"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(bad_id.status, Some(2));
    assert_eq!(bad_id.stdout, "");
    assert_eq!(bad_id.stderr_json()["error"]["code"], "usage");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn auth_exit_3_missing_credentials_and_http_401_403() {
    let missing_mw = CliCommand::new(&["--json", "category", "list"])
        .no_credentials()
        .run()
        .await;
    assert_eq!(missing_mw.status, Some(3), "stderr={}", missing_mw.stderr);
    assert_eq!(missing_mw.stdout, "");
    assert_eq!(missing_mw.stderr_json()["error"]["code"], "auth");

    let server_401 = LoopbackServer::start(router(|_| {
        MockResponse::json(401, r#"{"message":"unauthorized"}"#)
    }))
    .await;
    let out_401 = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server_401.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out_401.status, Some(3), "stderr={}", out_401.stderr);
    assert_eq!(out_401.stdout, "");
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
    assert_eq!(out_403.stdout, "");
    assert_eq!(out_403.stderr_json()["error"]["code"], "auth");
    server_403.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn not_found_exit_4_http_404() {
    let server = LoopbackServer::start(router(|_| {
        MockResponse::json(404, r#"{"message":"missing"}"#)
    }))
    .await;
    let out = CliCommand::new(&["--json", "post", "list", BLOG_APP])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out.status, Some(4), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "not_found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn api_exit_5_http_500_and_metaweblog_fault() {
    let server =
        LoopbackServer::start(router(|_| MockResponse::json(500, r#"{"message":"boom"}"#))).await;
    let out = CliCommand::new(&["--json", "post", "list", BLOG_APP])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out.status, Some(5), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "api");
    server.shutdown().await;

    let mw = LoopbackServer::start(router(|_| {
        MockResponse::xml(200, xml_fault(500, "server fault"))
    }))
    .await;
    let out_mw = CliCommand::new(&["--json", "category", "list"])
        .metaweblog_base(&mw.metaweblog_base)
        .metaweblog_only()
        .run()
        .await;
    assert_eq!(out_mw.status, Some(5), "stderr={}", out_mw.stderr);
    assert_eq!(out_mw.stdout, "");
    assert_eq!(out_mw.stderr_json()["error"]["code"], "api");
    mw.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn io_exit_6_missing_markdown_file() {
    let out = CliCommand::new(&[
        "--json",
        "post",
        "create",
        "/no/such/cnblogs-markdown-file-xyz.md",
    ])
    .metaweblog_only()
    .run()
    .await;
    assert_eq!(out.status, Some(6), "stderr={}", out.stderr);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr_json()["error"]["code"], "io");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn decode_exit_7_malformed_json_and_xml() {
    let json_server = LoopbackServer::start(router(|_| MockResponse::json(200, "{not-json"))).await;
    let out_json = CliCommand::new(&["--json", "post", "list", BLOG_APP])
        .openapi_base(&json_server.openapi_base)
        .openapi_only()
        .run()
        .await;
    assert_eq!(out_json.status, Some(7), "stderr={}", out_json.stderr);
    assert_eq!(out_json.stdout, "");
    assert_eq!(out_json.stderr_json()["error"]["code"], "decode");
    json_server.shutdown().await;

    let xml_server = LoopbackServer::start(router(|_| MockResponse::xml(200, "<not-xml"))).await;
    let out_xml = CliCommand::new(&["--json", "category", "list"])
        .metaweblog_base(&xml_server.metaweblog_base)
        .metaweblog_only()
        .run()
        .await;
    assert_eq!(out_xml.status, Some(7), "stderr={}", out_xml.stderr);
    assert_eq!(out_xml.stdout, "");
    assert_eq!(out_xml.stderr_json()["error"]["code"], "decode");
    xml_server.shutdown().await;
}

fn deny_all() -> RequestHandler {
    Arc::new(|_req: &common::CapturedRequest| {
        MockResponse::json(500, r#"{"message":"dry-run must not hit the network"}"#)
    })
}

fn assert_dry_run_ok(out: &common::CliOutput, method: &str) {
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    assert!(out.raw.stderr.is_empty() || !out.stderr.contains(OPENAPI_TOKEN));
    out.assert_no_secret_leak();
    let value = out.stdout_json();
    assert_eq!(value["dry_run"], true);
    assert_eq!(value["method"], method);
    let encoded = value.to_string();
    assert!(!encoded.contains(OPENAPI_TOKEN));
    assert!(!encoded.contains(METAWEBLOG_TOKEN));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dry_run_commands_make_zero_network_calls_and_redact_secrets() {
    let server = LoopbackServer::start(deny_all()).await;

    // OpenAPI-style dry-runs
    let ing_create =
        CliCommand::new(&["--json", "ing", "create", "hi", "--is-private", "--dry-run"])
            .openapi_base(&server.openapi_base)
            .run()
            .await;
    assert_dry_run_ok(&ing_create, "POST");
    assert_eq!(ing_create.stdout_json()["body"]["isPrivate"], true);

    let ing_replay = CliCommand::new(&["--json", "ing", "replay", "--id", "1", "x", "--dry-run"])
        .openapi_base(&server.openapi_base)
        .run()
        .await;
    assert_dry_run_ok(&ing_replay, "POST");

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

    // MetaWeblog dry-runs (target includes overridden base; secrets redacted in body)
    let post_create = CliCommand::new(&["--json", "post", "create", "-", "--dry-run"])
        .metaweblog_base(&server.metaweblog_base)
        .openapi_base(&server.openapi_base)
        .stdin_str("---\ntitle: t\n---\n\nbody\n")
        .run()
        .await;
    assert_dry_run_ok(&post_create, "metaWeblog.newPost");
    assert!(
        post_create.stdout_json()["target"]
            .as_str()
            .unwrap()
            .contains(&server.metaweblog_base)
    );
    assert_eq!(post_create.stdout_json()["body"]["password"], "***");

    let post_delete = CliCommand::new(&["--json", "post", "delete", "1", "--yes", "--dry-run"])
        .metaweblog_base(&server.metaweblog_base)
        .openapi_base(&server.openapi_base)
        .run()
        .await;
    assert_dry_run_ok(&post_delete, "blogger.deletePost");
    assert_eq!(post_delete.stdout_json()["body"]["password"], "***");

    let cat = CliCommand::new(&["--json", "category", "create", "Rust", "--dry-run"])
        .metaweblog_base(&server.metaweblog_base)
        .openapi_base(&server.openapi_base)
        .run()
        .await;
    assert_dry_run_ok(&cat, "wp.newCategory");
    assert_eq!(cat.stdout_json()["body"]["password"], "***");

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
    .metaweblog_base(&server.metaweblog_base)
    .openapi_base(&server.openapi_base)
    .run()
    .await;
    assert_dry_run_ok(&image, "metaWeblog.newMediaObject");
    assert_eq!(image.stdout_json()["body"]["password"], "***");
    // `bits` is a secret key and is redacted by write_guard (placeholder never leaves).
    assert_eq!(image.stdout_json()["body"]["file"]["bits"], "***");
    common::remove_home(&home);

    assert_eq!(
        server.request_count(),
        0,
        "dry-run must not contact the loopback mock"
    );
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn metaweblog_username_env_is_xmlrpc_user_not_url_blog_app() {
    const MW_USER: &str = "mw-login";
    let server = LoopbackServer::start(xml_router(|req| {
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, format!("/metaweblog/{BLOG_APP}"));
        assert!(
            req.body_utf8()
                .contains(&format!("<string>{MW_USER}</string>")),
            "username missing from {}",
            req.body_utf8()
        );
        assert!(
            !req.body_utf8()
                .contains(&format!("<string>{BLOG_APP}</string>")),
            "blog_app must not be the XML-RPC username: {}",
            req.body_utf8()
        );
        assert_method(req, "metaWeblog.getCategories");
        MockResponse::xml(200, xml_ok_categories())
    }))
    .await;

    let listed = CliCommand::new(&["--json", "category", "list"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_only()
        .metaweblog_username(MW_USER)
        .run()
        .await;
    assert_eq!(listed.status, Some(0), "stderr={}", listed.stderr);
    assert_eq!(server.request_count(), 1);

    let dry = CliCommand::new(&["--json", "category", "create", "Rust", "--dry-run"])
        .metaweblog_base(&server.metaweblog_base)
        .metaweblog_username(MW_USER)
        .run()
        .await;
    assert_eq!(dry.status, Some(0), "stderr={}", dry.stderr);
    let report = dry.stdout_json();
    assert_eq!(report["dry_run"], true);
    assert_eq!(report["body"]["username"], MW_USER);
    assert_eq!(report["body"]["password"], "***");
    let target = report["target"].as_str().unwrap();
    assert!(target.ends_with(&format!("/{BLOG_APP}")));
    assert!(!target.contains(MW_USER));
    assert_eq!(
        server.request_count(),
        1,
        "dry-run must not call the network"
    );
    dry.assert_no_secret_leak();

    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_delete_dry_run_json_without_yes_makes_no_request() {
    let server = LoopbackServer::start(deny_all()).await;
    let out = CliCommand::new(&["--json", "post", "delete", "42", "--dry-run"])
        .metaweblog_base(&server.metaweblog_base)
        .run()
        .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    let value = out.stdout_json();
    assert_eq!(value["dry_run"], true);
    assert_eq!(value["method"], "blogger.deletePost");
    assert_eq!(value["body"]["password"], "***");
    assert_eq!(value["body"]["username"], BLOG_APP);
    assert_eq!(server.request_count(), 0);
    out.assert_no_secret_leak();
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn post_show_empty_body_is_not_found() {
    let server = LoopbackServer::start(openapi_router(|req| {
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
    let err = out.stderr_json();
    assert_eq!(err["error"]["code"], "not_found");
    assert_eq!(err["error"]["message"], "post 42 not found");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_status_json_shows_configured_metaweblog_username() {
    let server = LoopbackServer::start(openapi_router(|req| {
        assert_eq!(req.path, "/api/users");
        MockResponse::json(200, user_info_json())
    }))
    .await;

    let out = CliCommand::new(&["--json", "user", "status"])
        .openapi_base(&server.openapi_base)
        .openapi_only()
        .metaweblog_username("mw-login")
        .run()
        .await;
    assert_eq!(out.status, Some(0), "stderr={}", out.stderr);
    let value = out.stdout_json();
    assert_eq!(value["authenticated"], true);
    assert_eq!(value["display_name"], "Ada");
    assert_eq!(value["blog_app"], BLOG_APP);
    assert_eq!(value["metaweblog_username"], "mw-login");
    server.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn user_login_metaweblog_username_alone_or_with_token() {
    let username_only = CliCommand::new(&[
        "--json",
        "user",
        "login",
        "--metaweblog-username",
        "mw-login",
    ])
    .no_credentials()
    .run()
    .await;
    assert_eq!(
        username_only.status,
        Some(0),
        "stderr={}",
        username_only.stderr
    );
    let saved = username_only.stdout_json();
    assert_eq!(saved["metaweblog_username_saved"], true);
    assert!(saved.get("metaweblog_token_saved").is_none());

    let both = CliCommand::new(&[
        "--json",
        "user",
        "login",
        "--metaweblog-token",
        "mw-secret-value",
        "--metaweblog-username",
        "mw-login",
    ])
    .no_credentials()
    .run()
    .await;
    assert_eq!(both.status, Some(0), "stderr={}", both.stderr);
    let saved_both = both.stdout_json();
    assert_eq!(saved_both["metaweblog_token_saved"], true);
    assert_eq!(saved_both["metaweblog_username_saved"], true);
    assert!(!both.stdout.contains("mw-secret-value"));
}
