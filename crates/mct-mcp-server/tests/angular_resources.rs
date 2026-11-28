//! An Angular `@Component`'s `templateUrl` and `styleUrls` link the class
//! to its template and stylesheet across languages.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "common/server.rs"]
mod server_fixture;
use server_fixture::build_server_at as build_server;

#[path = "common/all_content.rs"]
mod all_content;
use all_content::content_of;

use serde_json::json;

#[tokio::test]
async fn a_component_imports_its_template_and_stylesheet_files() {
    let root = std::env::temp_dir().join(format!("mct-angular-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, contents) in [
        (
            "src/app/hero.component.ts",
            "import { Component } from '@angular/core';\n\
             @Component({\n  selector: 'app-hero',\n  templateUrl: './hero.component.html',\n  \
             styleUrls: ['./hero.component.css'],\n})\nexport class HeroComponent {}\n",
        ),
        (
            "src/app/hero.component.html",
            "<h2 id=\"title\">Hero</h2>\n",
        ),
        ("src/app/hero.component.css", "h2 { color: red; }\n"),
    ] {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, contents).unwrap();
    }
    let server = build_server(&root).await;

    let Some(serde_json::Value::Object(args)) = Some(json!({
        "symbol": "hero.component",
        "format": "text",
    })) else {
        unreachable!()
    };
    let result = server
        .call_read_only_tool("find_references", Some(args))
        .await
        .unwrap_or_else(|err| panic!("find_references failed: {}", err.message));
    let out = content_of(&result);
    let imports: Vec<&str> = out
        .lines()
        .filter(|line| line.contains("src/app/hero.component.ts:"))
        .collect();
    assert_eq!(imports.len(), 2, "{out}");
    assert!(
        imports
            .iter()
            .any(|line| line.contains(":4:") && line.contains("hero.component.html")),
        "{out}"
    );
    assert!(
        imports
            .iter()
            .any(|line| line.contains(":5:") && line.contains("hero.component.css")),
        "{out}"
    );
}
