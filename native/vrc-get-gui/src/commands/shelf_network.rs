// SPDX-License-Identifier: MPL-2.0
use super::*;
use regex::Regex;
use reqwest::Client;
use std::time::Duration;
const RELEASE: &str = "https://api.github.com/repos/Kevanko/vrc-shelf/releases/latest";
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn rx(s: &str) -> Regex {
    Regex::new(s).expect("constant pattern")
}
fn product_url(s: &str) -> bool {
    rx(r"^https://(?:[a-zA-Z0-9-]+\.gumroad\.com/l/[\w-]+|jinxxy\.com/[\w.-]+/[\w.-]+|(?:[\w-]+\.)?booth\.pm/(?:[a-z-]+/)?items/\d+)$").is_match(s)
}
fn decode(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
fn results(page: &str, query: &str) -> Value {
    let mut hits = BTreeMap::new();
    for m in
        rx(r#"<a href="(https://[a-zA-Z0-9-]+\.gumroad\.com/l/[\w-]+)(?:\?[^"]*)?">([^<]+)</a>"#)
            .captures_iter(page)
    {
        hits.insert(m[1].to_owned(), json!({"url":&m[1],"title":decode(&m[2])}));
    }
    if let Some((_, tail)) = page.split_once("data-page=\"")
        && let Some((s, _)) = tail.split_once('"')
        && let Ok(data) = serde_json::from_str::<Value>(&decode(s))
        && let Some(items) = data["props"]["search_results"]["products"].as_array()
    {
        for i in items {
            let url = string(i, "url").split('?').next().unwrap();
            if !product_url(url) {
                continue;
            }
            hits.insert(url.into(),json!({"url":url,"title":string(i,"name"),"author":string(&i["seller"],"name"),"image":string(i,"thumbnail_url")}));
        }
    }
    let terms = query.to_lowercase();
    let mut list: Vec<_> = hits.into_values().collect();
    list.sort_by_key(|r| {
        let s = string(r, "title").to_lowercase();
        std::cmp::Reverse(terms.split_whitespace().filter(|w| s.contains(w)).count())
    });
    list.truncate(16);
    json!(list)
}
fn string<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
async fn fetch(url: &str, max: usize, redirect: bool) -> Result<Vec<u8>> {
    let policy = if redirect {
        reqwest::redirect::Policy::limited(5)
    } else {
        reqwest::redirect::Policy::none()
    };
    let client = Client::builder()
        .https_only(true)
        .user_agent(concat!("VRC-Shelf/",env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(if max > 5000000 { 180 } else { 14 }))
        .redirect(policy)
        .build()
        .map_err(io::Error::other)?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(io::Error::other)?
        .error_for_status()
        .map_err(io::Error::other)?;
    if !response.status().is_success() {
        return Err(err("Не удалось загрузить файл"));
    }
    let mut data = vec![];
    while let Some(chunk) = response.chunk().await.map_err(io::Error::other)? {
        if data.len() + chunk.len() > max {
            return Err(err("Превышен размер файла"));
        }
        data.extend_from_slice(&chunk)
    }
    Ok(data)
}
fn select(v: &Value) -> Result<Option<(String, String, String, usize, String)>> {
    let tag = string(v, "tag_name");
    let ver = tag
        .strip_prefix('v')
        .ok_or_else(|| err("Недопустимый релиз"))?;
    if v["draft"] != false
        || v["prerelease"] != false
        || !rx(r"^\d{1,6}\.\d{1,6}\.\d{1,6}$").is_match(ver)
        || semver::Version::parse(ver).map_err(io::Error::other)?
            <= semver::Version::parse(VERSION).unwrap()
    {
        return Ok(None);
    }
    let name = if cfg!(windows) {
        format!("VRC-Shelf-Plus-Setup-{ver}.exe")
    } else {
        format!("vrc-shelf_{ver}_amd64.deb")
    };
    let url = format!("https://github.com/Kevanko/vrc-shelf/releases/download/{tag}/{name}");
    for a in v["assets"].as_array().into_iter().flatten() {
        if a["name"] == name
            && a["browser_download_url"] == url
            && let Some(size) = a["size"].as_u64()
            && (1..=268435456).contains(&size)
            && let Some(sha) = string(a, "digest").strip_prefix("sha256:")
            && sha.len() == 64
            && sha.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Ok(Some((ver.into(), name, url, size as usize, sha.into())));
        }
    }
    Err(err("Нет проверяемого установщика VRC Shelf Plus"))
}
async fn update(home: &Path, q: &Value, op: &str, out: &mut Value) -> Result<()> {
    let raw = fetch(RELEASE, 1 << 20, false).await?;
    let data = serde_json::from_slice(&raw)?;
    if let Some((ver, name, url, size, sha)) = select(&data)? {
        out["available"] = json!(ver);
        if matches!(op, "install" | "download") {
            if q["expected"] != ver {
                return Err(err("Версия изменилась. Проверьте обновления ещё раз"));
            }
            let dir = home.join("updates");
            fs::create_dir_all(&dir)?;
            let target = dir.join(name);
            let buf = fetch(&url, size, true).await?;
            if buf.len() != size || hex::encode(Sha256::digest(&buf)) != sha {
                return Err(err("Контрольная сумма установщика не совпала"));
            }
            let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
            io::Write::write_all(&mut tmp, &buf)?;
            tmp.as_file().sync_all()?;
            drop(tmp.persist(&target).map_err(|e| e.error)?);
            if hex::encode(Sha256::digest(fs::read(&target)?)) != sha {
                return Err(err("Не удалось проверить сохранённый файл"));
            }
            if cfg!(windows) && op == "install" {
                std::process::Command::new(target)
                    .arg(format!("/WAITPID={}", std::process::id()))
                    .spawn()?;
                out["installing"] = json!(true)
            } else {
                open::that(dir)?;
                out["downloaded"] = json!(true)
            }
        }
    }
    Ok(())
}
pub(in crate::commands) async fn request(home: &Path, q: &Value) -> Result<Value> {
    let op = string(q, "op");
    if matches!(op, "auto" | "check" | "install" | "download") {
        let file = home.join("release.json");
        let old = read(&file)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if op == "auto"
            && old["installed"] == VERSION
            && old["next"].as_u64().unwrap_or_default() > now
        {
            return Ok(old);
        }
        let mut out =
            json!({"installed":VERSION,"attempt":now,"success":old["success"],"next":now+900});
        match update(home, q, op, &mut out).await {
            Err(e) => out["failure"] = json!(e.to_string().chars().take(180).collect::<String>()),
            Ok(()) => {
                out["success"] = json!(now);
                out["next"] = json!(now + 3600)
            }
        }
        if out["installing"] != true {
            save(&file, &out)?
        }
        return Ok(out);
    }
    if op == "store" {
        let query = string(q, "query")
            .trim()
            .chars()
            .take(100)
            .collect::<String>();
        if query.is_empty() || query.contains(['/', '\\', ':']) {
            return Err(err("Введите название товара без пути"));
        }
        let url = url::Url::parse_with_params("https://gumroad.com/discover", &[("query", &query)])
            .unwrap();
        return Ok(results(
            &String::from_utf8_lossy(&fetch(url.as_str(), 4000000, true).await?),
            &query,
        ));
    }
    let key = string(q, "sha");
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(err("Неизвестный пакет"));
    }
    let path = home.join("products.json");
    let cover = home.join("covers").join(format!("{key}.json"));
    if op == "cover" {
        return Ok(json!(string(&read(cover)?, "data")));
    }
    let mut products = read(&path)?;
    let item = &q["product"];
    let mut art = None;
    let mut preserve = false;
    if item.is_null() {
        if let Some(obj) = products.as_object_mut() {
            obj.remove(key);
        }
    } else {
        let url = string(item, "url")
            .trim()
            .split('?')
            .next()
            .unwrap()
            .trim_end_matches('/');
        if !(url.is_empty() && !string(item,"title").trim().is_empty()) && !product_url(url) {
            return Err(err("Укажите ссылку на товар Gumroad, Jinxxy или BOOTH"));
        }
        let image = string(item, "image");
        preserve=image.is_empty()&&string(&products[key],"url")==url;
        if rx(r"^https://public-files\.gumroad\.com/[\w-]+$").is_match(image)
            && let Ok(bytes) = fetch(image, 1500000, false).await
        {
            art = catalog::image(&bytes)
        }
        let title = string(item, "title").trim();
        let title = if title.is_empty() { url } else { title };
        products[key] = json!({"url":url,"title":title.chars().take(250).collect::<String>(),"author":if preserve {string(&products[key],"author")}else{string(item,"author")}.chars().take(100).collect::<String>(),"cover":art.is_some()||(preserve&&regular(&cover))})
    }
    if let Some(data) = art {
        save(&cover, &json!({"data":data}))?
    } else if !preserve && regular(&cover) {
        fs::remove_file(cover)?
    }
    save(&path, &products)?;
    Ok(products)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shelf_only() {
        let mut release = json!({"draft":false,"prerelease":false,"tag_name":"v99999.0.1","assets":[{"name":"ALCOM.exe","browser_download_url":"https://github.com/vrc-get/vrc-get/releases/download/v99999.0.1/ALCOM.exe","size":10,"digest":format!("sha256:{}","a".repeat(64))}]});
        assert!(select(&release).is_err());
        if cfg!(windows) {
            release["assets"][0]["name"] = json!("VRC-Shelf-Plus-Setup-99999.0.1.exe");
            assert!(select(&release).is_err());
            release["assets"][0]["browser_download_url"] = json!(
                "https://github.com/Kevanko/vrc-shelf/releases/download/v99999.0.1/VRC-Shelf-Plus-Setup-99999.0.1.exe"
            );
            assert!(select(&release).unwrap().is_some());
            release["tag_name"]=json!(format!("v{VERSION}"));
            assert!(select(&release).unwrap().is_none())
        }
    }
    #[test]
    fn store_links() {
        assert!(product_url("https://jinxxy.com/shop/item"));
        assert!(!product_url("https://jinxxy.com.example.com/shop/item"));
        assert_eq!(
            results(
                r#"<a href="https://model.gumroad.com/l/model">Coat &amp; hat</a>"#,
                "Coat"
            )[0]["title"],
            "Coat & hat"
        )
    }
}
