//! Maven dependency declarations.

use std::collections::HashMap;

use super::ManifestDependency;

/// Read the project and profile dependency lists, including managed
/// dependencies. Substitute local properties without loading parent POMs.
pub(super) fn parse_pom_xml(contents: &str) -> Vec<ManifestDependency> {
    let Some(project) = elements(contents).find(|(name, _)| *name == "project") else {
        return Vec::new();
    };
    let project_properties = properties(project.1);
    let mut deps = Vec::new();
    for (name, body) in elements(project.1) {
        if name == "profiles" {
            for (_, profile) in elements(body).filter(|(name, _)| *name == "profile") {
                let profile_properties = properties(profile);
                for (name, body) in elements(profile) {
                    read_dependencies(
                        name,
                        body,
                        &[&profile_properties, &project_properties],
                        &mut deps,
                    );
                }
            }
        } else {
            read_dependencies(name, body, &[&project_properties], &mut deps);
        }
    }
    deps
}

fn read_dependencies(
    name: &str,
    body: &str,
    properties: &[&HashMap<&str, &str>],
    deps: &mut Vec<ManifestDependency>,
) {
    let body = match name {
        "dependencies" => body,
        "dependencyManagement" => {
            let Some(list) = child(body, "dependencies") else {
                return;
            };
            list
        }
        _ => return,
    };
    for (_, dependency) in elements(body).filter(|(name, _)| *name == "dependency") {
        let (Some(group), Some(artifact)) = (
            child(dependency, "groupId").and_then(text_value),
            child(dependency, "artifactId").and_then(text_value),
        ) else {
            continue;
        };
        deps.push(ManifestDependency {
            name: format!("{group}:{artifact}"),
            version: child(dependency, "version")
                .and_then(text_value)
                .map(|value| substitute(value, properties)),
        });
    }
}

fn properties(body: &str) -> HashMap<&str, &str> {
    child(body, "properties")
        .into_iter()
        .flat_map(elements)
        .filter_map(|(name, body)| Some((name, text_value(body)?)))
        .collect()
}

/// Replace each reference defined in this POM, keeping unresolved values.
fn substitute(value: &str, properties: &[&HashMap<&str, &str>]) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some((before, after)) = rest.split_once("${") {
        let Some((key, tail)) = after.split_once('}') else {
            break;
        };
        out.push_str(before);
        match properties.iter().find_map(|scope| scope.get(key)) {
            Some(defined) => out.push_str(defined),
            None => {
                out.push_str("${");
                out.push_str(key);
                out.push('}');
            }
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn child<'t>(body: &'t str, tag: &str) -> Option<&'t str> {
    elements(body).find_map(|(name, body)| (name == tag).then_some(body))
}

fn text_value(body: &str) -> Option<&str> {
    let body = body.trim();
    let value = match body
        .strip_prefix("<![CDATA[")
        .and_then(|b| b.strip_suffix("]]>"))
    {
        Some(cdata) => cdata.trim(),
        None if !body.contains('<') => body,
        None => return None,
    };
    (!value.is_empty()).then_some(value)
}

/// Iterate over direct XML children, skipping comments, processing
/// instructions and CDATA while finding each element's closing tag.
fn elements(mut text: &str) -> impl Iterator<Item = (&str, &str)> {
    std::iter::from_fn(move || {
        let (_, open, body) = next_tag(text)?;
        if open.starts_with('/') {
            text = "";
            return None;
        }
        let name = tag_name(open);
        if open.ends_with('/') {
            text = body;
            return Some((name, ""));
        }
        let mut depth = 1usize;
        let mut rest = body;
        while let Some((start, tag, tail)) = next_tag(rest) {
            if let Some(close) = tag.strip_prefix('/') {
                depth -= 1;
                if depth == 0 {
                    if tag_name(close) != name {
                        break;
                    }
                    text = tail;
                    let end = body.len() - rest.len() + start;
                    return Some((name, &body[..end]));
                }
            } else if !tag.ends_with('/') {
                depth += 1;
            }
            rest = tail;
        }
        text = "";
        None
    })
}

fn tag_name(tag: &str) -> &str {
    let end = tag
        .find(|c: char| c.is_whitespace() || c == '/')
        .unwrap_or(tag.len());
    tag[..end].rsplit(':').next().unwrap_or_default()
}

fn next_tag(text: &str) -> Option<(usize, &str, &str)> {
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        if let Some((prefix, suffix)) = [("!--", "-->"), ("![CDATA[", "]]>"), ("?", "?>")]
            .into_iter()
            .find(|(prefix, _)| after.starts_with(prefix))
        {
            rest = after[prefix.len()..].split_once(suffix)?.1;
            continue;
        }
        let declaration = after.starts_with('!');
        let end = markup_end(after, declaration)?;
        let tail = &after[end + 1..];
        if !declaration {
            return Some((
                text.len() - rest.len() + start,
                after[..end].trim_end(),
                tail,
            ));
        }
        rest = tail;
    }
    None
}

fn markup_end(text: &str, declaration: bool) -> Option<usize> {
    let mut quote = None;
    let mut subset = false;
    for (i, c) in text.char_indices() {
        if let Some(open) = quote {
            if c == open {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '[' if declaration => subset = true,
            ']' => subset = false,
            '>' if !subset => return Some(i),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deps(contents: &str) -> Vec<(String, Option<String>)> {
        parse_pom_xml(contents)
            .into_iter()
            .map(|d| (d.name, d.version))
            .collect()
    }

    #[test]
    fn dependencies_are_group_artifact_with_property_versions() {
        let pom = r#"<project>
          <parent><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-parent</artifactId><version>3.3.0</version></parent>
          <properties><jackson.version>2.17.1</jackson.version></properties>
          <dependencyManagement><dependencies>
            <dependency><groupId>org.junit</groupId><artifactId>junit-bom</artifactId><version>5.10.2</version><type>pom</type></dependency>
          </dependencies></dependencyManagement>
          <dependencies>
            <dependency>
              <groupId>com.fasterxml.jackson.core</groupId>
              <artifactId>jackson-databind</artifactId>
              <version>${jackson.version}</version>
              <exclusions><exclusion><groupId>x</groupId><artifactId>y</artifactId></exclusion></exclusions>
            </dependency>
            <dependency><groupId>org.slf4j</groupId><artifactId>slf4j-api</artifactId><version>${project.version}</version></dependency>
            <dependency><groupId>org.junit.jupiter</groupId><artifactId>junit-jupiter</artifactId><scope>test</scope></dependency>
            <!-- <dependency><groupId>old</groupId><artifactId>gone</artifactId></dependency> -->
          </dependencies>
          <build><plugins><plugin><artifactId>maven-surefire-plugin</artifactId>
            <dependencies><dependency><groupId>p</groupId><artifactId>plugin-dep</artifactId></dependency></dependencies>
          </plugin></plugins></build>
        </project>"#;
        assert_eq!(
            deps(pom),
            [
                ("org.junit:junit-bom".into(), Some("5.10.2".into())),
                (
                    "com.fasterxml.jackson.core:jackson-databind".into(),
                    Some("2.17.1".into())
                ),
                (
                    "org.slf4j:slf4j-api".into(),
                    Some("${project.version}".into())
                ),
                ("org.junit.jupiter:junit-jupiter".into(), None),
            ]
        );
    }
    #[test]
    fn only_project_and_profile_dependencies_are_read() {
        let pom = r#"<m:project xmlns:m="http://maven.apache.org/POM/4.0.0">
          <m:properties><m:dep.version><![CDATA[1.2.3]]></m:dep.version></m:properties>
          <m:dependencies><m:dependency >
            <m:groupId>acme</m:groupId><m:artifactId>app</m:artifactId>
            <m:version>${dep.version}</m:version>
          </m:dependency></m:dependencies>
          <m:build><m:plugins><m:plugin><m:configuration>
            <m:dependencies><m:dependency><m:groupId>fake</m:groupId><m:artifactId>configured</m:artifactId></m:dependency></m:dependencies>
          </m:configuration></m:plugin></m:plugins></m:build>
          <m:profiles><m:profile><m:dependencies><m:dependency>
            <m:groupId>acme</m:groupId><m:artifactId>profile</m:artifactId>
          </m:dependency></m:dependencies></m:profile></m:profiles>
        </m:project>"#;
        assert_eq!(
            deps(pom),
            [
                ("acme:app".into(), Some("1.2.3".into())),
                ("acme:profile".into(), None),
            ]
        );
    }

    #[test]
    fn ignores_dependency_shaped_plugin_configuration_and_cdata() {
        let pom = r#"<project>
          <description><![CDATA[<dependency><groupId>fake</groupId><artifactId>example</artifactId></dependency>]]></description>
          <build><plugins><plugin id="test"><configuration>
            <dependency><groupId>fake</groupId><artifactId>configured</artifactId></dependency>
          </configuration></plugin></plugins></build>
          <dependencies><dependency ><groupId>acme</groupId><artifactId>real</artifactId></dependency></dependencies>
        </project>"#;
        assert_eq!(deps(pom), [("acme:real".into(), None)]);
    }
}
