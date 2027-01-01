//! Extract only the public fields that the metadata reader advertises.

use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub version: String,
    build: u32,
}

#[derive(Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Documentation {
    documentation: String,
    license: String,
    contributing: String,
}

#[derive(Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Build {
    minimum_autoconf: String,
    headers: Vec<String>,
    files: Vec<String>,
}

// Require one declaration. Silently taking the first could publish a stale value.
fn field<'a>(text: &'a str, prefix: &str, suffix: &str) -> Result<&'a str, String> {
    let mut matches = text
        .lines()
        .filter_map(|line| line.trim().strip_prefix(prefix));
    let value = matches.next().and_then(|line| line.strip_suffix(suffix));
    match (value, matches.next()) {
        (Some(value), None) => Ok(value),
        _ => Err(format!("Expected one declaration starting with {prefix}")),
    }
}

pub fn version(header: &str) -> Result<Version, String> {
    let number = |name| {
        let value = field(header, name, "")?;
        if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("Expected digits for {name}"));
        }
        Ok(value)
    };
    let major = number("#define NMAP_MAJOR ")?;
    let minor = number("#define NMAP_MINOR ")?;
    let special = field(header, "#define NMAP_SPECIAL \"", "\"")?;
    let build = number("#define NMAP_BUILD ")?
        .parse()
        .map_err(|_| "Invalid build number")?;
    Ok(Version {
        version: format!("{major}.{minor}{special}"),
        build,
    })
}

pub fn documentation(readme: &str) -> Result<Documentation, String> {
    let link = |label: &str| {
        let start = format!("[{label}](");
        let mut refs = readme.match_indices(&start).map(|(index, _)| {
            readme[index + start.len()..]
                .split_once(')')
                .map(|(url, _)| url)
        });
        let allowed = |url: &str| match label {
            "CONTRIBUTING.md" => url == label,
            _ => url.starts_with("https://nmap.org/") && !url.contains(char::is_whitespace),
        };
        match (refs.next().flatten(), refs.next()) {
            (Some(url), None) if allowed(url) => Ok(url.to_owned()),
            _ => Err(format!("Invalid or ambiguous reference for {label}")),
        }
    };
    Ok(Documentation {
        documentation: link("on the Nmap.org website")?,
        license: link("Nmap Copyright and Licensing")?,
        contributing: link("CONTRIBUTING.md")?,
    })
}

pub fn build(configure: &str) -> Result<Build, String> {
    let required = |prefix, suffix| {
        let value = field(configure, prefix, suffix)?.trim();
        if value.is_empty() {
            return Err(format!("Empty declaration starting with {prefix}"));
        }
        Ok(value)
    };
    let names = |key| -> Result<Vec<String>, String> {
        Ok(required(key, "])")?
            .split_whitespace()
            .map(str::to_owned)
            .collect())
    };
    Ok(Build {
        minimum_autoconf: required("AC_PREREQ(", ")")?.to_owned(),
        headers: names("AC_CONFIG_HEADERS([")?,
        files: names("AC_CONFIG_FILES([")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEADER: &str = "#define NMAP_MAJOR 6\n#define NMAP_MINOR 02\n\
        #define NMAP_SPECIAL \"\"\n#define NMAP_BUILD 8\n";

    #[test]
    fn version_preserves_minor_digits_and_suffix() {
        let v = version(HEADER).unwrap();
        assert_eq!((v.version.as_str(), v.build), ("6.02", 8));
        let beta = HEADER.replace("\"\"", "\"BETA2\"");
        assert_eq!(version(&beta).unwrap().version, "6.02BETA2");
    }

    #[test]
    fn missing_duplicate_and_invalid_values_fail_closed() {
        assert!(version("").is_err());
        assert!(version(&HEADER.repeat(2)).is_err());
        assert!(version(&HEADER.replace("02", "x")).is_err());
        assert!(version(&HEADER.replace("8", "4294967296")).is_err());
        assert!(build("AC_PREREQ(2.71)").is_err());
    }

    #[test]
    fn empty_build_declarations_are_rejected() {
        let input = "AC_PREREQ(2.71)\nAC_CONFIG_HEADERS([x.h])\nAC_CONFIG_FILES([Makefile])";
        for value in ["2.71", "x.h", "Makefile"] {
            for blank in ["", " \t "] {
                let incomplete = input.replace(value, blank);
                assert!(build(&incomplete).is_err(), "accepted {incomplete:?}");
            }
        }
    }

    #[test]
    fn build_declarations_preserve_order() {
        let input = "AC_PREREQ( 2.71 )\nAC_CONFIG_HEADERS([x.h y.h])\n\
            AC_CONFIG_FILES([Makefile lib/Makefile])\n";
        assert_eq!(
            json!(build(input).unwrap()),
            json!({
                "minimumAutoconf": "2.71",
                "headers": ["x.h", "y.h"],
                "files": ["Makefile", "lib/Makefile"]
            })
        );
    }

    #[test]
    fn links_are_unique_project_references() {
        let readme = "[on the Nmap.org website](https://nmap.org/guide.html)\n\
            [Nmap Copyright and Licensing](https://nmap.org/license.html)\n\
            [CONTRIBUTING.md](CONTRIBUTING.md)\n";
        assert_eq!(
            documentation(readme).unwrap().documentation,
            "https://nmap.org/guide.html"
        );
        assert!(documentation(&readme.repeat(2)).is_err());
        assert!(documentation(&readme.replace("https://nmap.org/", "file:///")).is_err());
        assert!(documentation(&readme.replace("(CONTRIBUTING.md)", "(other.md)")).is_err());
    }
}
