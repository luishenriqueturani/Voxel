//! Busca de erro no Voxel: HTTP curto, HTML cortado, 3–5 fontes no modal.

use std::time::Duration;

use reqwest::header::USER_AGENT;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::paths::AppPaths;
use crate::text_model;

const SEARCH: &str = "https://html.duckduckgo.com/html/";
const MAX_BODY: usize = 256_000;
const MAX_HITS: usize = 5;
const MAX_QUERY: usize = 240;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub title: String,
    pub source: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchOutcome {
    pub hits: Vec<SearchHit>,
    pub can_opinion: bool,
}

/// Busca a consulta já montada. Sem rede ou sem resultados, falha para o nível 0.
///
/// # Errors
///
/// Falha se a consulta for vazia, a rede recusar ou o HTML não tiver fontes.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub async fn search_error(
    query: String,
    database: tauri::State<'_, Database>,
    paths: tauri::State<'_, AppPaths>,
) -> Result<SearchOutcome, String> {
    let query = clip_query(&query).ok_or_else(|| "consulta vazia".to_owned())?;
    let database = database.inner().clone();
    let paths = paths.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let html = fetch_html(&query)?;
        let hits = parse_hits(&html);
        if hits.is_empty() {
            return Err("sem fontes".to_owned());
        }
        let models = crate::models::libraries(&paths, &database);
        Ok(SearchOutcome {
            hits,
            can_opinion: text_model::can_opinion(&models),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn clip_query(query: &str) -> Option<String> {
    let trimmed: String = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_QUERY)
        .collect();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn fetch_html(query: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(3))
        .build()
        .map_err(|error| error.to_string())?;
    let url = reqwest::Url::parse_with_params(SEARCH, &[("q", query)])
        .map_err(|error| error.to_string())?;
    let response = client
        .get(url)
        .header(USER_AGENT, "Voxel/0.1 (Linux; error search)")
        .header("Accept", "text/html")
        .send()
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("busca HTTP {}", response.status().as_u16()));
    }
    let bytes = response.bytes().map_err(|error| error.to_string())?;
    let cut = bytes.len().min(MAX_BODY);
    Ok(String::from_utf8_lossy(&bytes[..cut]).into_owned())
}

fn parse_hits(html: &str) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    let mut rest = html;
    while hits.len() < MAX_HITS {
        let Some(rel) = rest.find("<a ") else {
            break;
        };
        let after = &rest[rel..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..=tag_end];
        rest = &after[tag_end + 1..];
        if !tag.contains("result__a") {
            continue;
        }
        let Some(href) = attr(tag, "href") else {
            continue;
        };
        let Some(close) = rest.find("</a>") else {
            break;
        };
        let title = decode_entities(&strip_tags(&rest[..close]));
        rest = &rest[close + 4..];
        let Some(url) = decode_result_url(&href) else {
            continue;
        };
        if hits.iter().any(|hit: &SearchHit| hit.url == url) {
            continue;
        }
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() {
            continue;
        }
        let source = source_of(&url);
        hits.push(SearchHit { title, source, url });
    }
    hits
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(tag[start..end].to_owned())
}

fn strip_tags(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        match rest[open..].find('>') {
            Some(end) => rest = &rest[open + end + 1..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn decode_result_url(href: &str) -> Option<String> {
    let mut raw = href.trim().to_owned();
    if let Some(rest) = raw.strip_prefix("//") {
        raw = format!("https://{rest}");
    }
    if let Some(encoded) = uddg_value(&raw) {
        raw = percent_decode(&encoded)?;
    }
    if !(raw.starts_with("https://") || raw.starts_with("http://")) {
        return None;
    }
    if raw.contains("duckduckgo.com/") && !raw.contains("uddg=") {
        return None;
    }
    Some(raw)
}

fn uddg_value(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "uddg").then(|| value.to_owned())
    })
}

fn source_of(url: &str) -> String {
    reqwest::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(ToOwned::to_owned))
        .map_or_else(
            || url.to_owned(),
            |host| host.trim_start_matches("www.").to_owned(),
        )
}

fn percent_decode(input: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '%' {
            let high = chars.get(index + 1)?.to_digit(16)?;
            let low = chars.get(index + 2)?.to_digit(16)?;
            bytes.push(u8::try_from((high * 16) + low).ok()?);
            index += 3;
            continue;
        }
        let ch = if chars[index] == '+' {
            ' '
        } else {
            chars[index]
        };
        bytes.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
        index += 1;
    }
    String::from_utf8(bytes).ok()
}

fn decode_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::{clip_query, decode_result_url, parse_hits};

    const SAMPLE: &str = r#"
<div class="result">
  <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fgithub.com%2FROCm%2FMIOpen">MIOpen ISA error</a>
</div>
<div class="result">
  <a class="result__a" href="https://docs.amd.com/hip">HIP runtime</a>
</div>
<div class="result">
  <a class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fgithub.com%2FROCm%2FMIOpen">duplicado</a>
</div>
"#;

    #[test]
    fn le_titulo_fonte_e_url() {
        let hits = parse_hits(SAMPLE);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "MIOpen ISA error");
        assert_eq!(hits[0].source, "github.com");
        assert_eq!(hits[0].url, "https://github.com/ROCm/MIOpen");
        assert_eq!(hits[1].url, "https://docs.amd.com/hip");
        assert_eq!(hits[1].source, "docs.amd.com");
    }

    #[test]
    fn recusa_consulta_vazia_e_corta_o_tamanho() {
        assert_eq!(clip_query("   "), None);
        assert_eq!(
            clip_query(" rocm   SIGSEGV ").as_deref(),
            Some("rocm SIGSEGV")
        );
        assert!(clip_query(&"x".repeat(300)).unwrap().chars().count() <= 240);
    }

    #[test]
    fn decodifica_o_redirecionamento_do_duckduckgo() {
        assert_eq!(
            decode_result_url("//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa"),
            Some("https://example.com/a".to_owned())
        );
        assert_eq!(decode_result_url("https://duckduckgo.com/about"), None);
    }
}
