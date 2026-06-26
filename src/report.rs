use crate::cluster::Analysis;
use crate::error::{PhotoTwinError, Result};
use crate::model::{ImageRecord, recommended_index};
use crate::scanner::ScanOutcome;
use crate::similarity::{SimilarityConfig, compare_records};
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use std::fmt::Write;
use std::fs;
use std::path::Path;

pub fn write_html_report(
    output: &Path,
    root: &Path,
    scan: &ScanOutcome,
    analysis: &Analysis,
    config: &SimilarityConfig,
) -> Result<()> {
    let mut html = String::new();
    write!(
        html,
        r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>PhotoTwin 相似图片检测报告</title>
<style>
:root {{ color-scheme: light; font-family: Inter, "Segoe UI", sans-serif; }}
body {{ margin: 0; background: #f4f6f8; color: #17202a; }}
header {{ padding: 34px max(24px, 6vw); background: #14213d; color: white; }}
header h1 {{ margin: 0 0 8px; font-size: 32px; }}
header p {{ margin: 0; color: #cbd5e1; }}
main {{ max-width: 1180px; margin: 0 auto; padding: 28px 20px 60px; }}
.stats {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(160px, 1fr)); gap: 14px; }}
.stat, .group {{ background: white; border-radius: 14px; box-shadow: 0 5px 20px #14213d12; }}
.stat {{ padding: 18px; }}
.stat strong {{ display: block; font-size: 28px; color: #ef8354; }}
.group {{ margin-top: 22px; padding: 20px; }}
.group h2 {{ margin-top: 0; }}
.cards {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 16px; }}
.card {{ border: 1px solid #e5e7eb; border-radius: 10px; overflow: hidden; background: #fafafa; }}
.card.recommended {{ border: 2px solid #2a9d8f; }}
.card img {{ width: 100%; height: 170px; object-fit: contain; background: #edf2f4; }}
.meta {{ padding: 12px; font-size: 13px; overflow-wrap: anywhere; }}
.badge {{ display: inline-block; padding: 3px 8px; border-radius: 99px; background: #d8f3dc; color: #176b4d; font-weight: 700; }}
.score {{ color: #52616b; }}
.empty {{ padding: 36px; text-align: center; background: white; border-radius: 14px; margin-top: 22px; }}
</style>
</head>
<body>
<header><h1>PhotoTwin 相似图片检测报告</h1><p>{}</p></header>
<main>
<section class="stats">
<div class="stat"><strong>{}</strong>张图片</div>
<div class="stat"><strong>{}</strong>个相似组</div>
<div class="stat"><strong>{}</strong>对相似图片</div>
<div class="stat"><strong>{}/{}</strong>候选比较</div>
</section>
"#,
        escape_html(&root.to_string_lossy()),
        scan.records.len(),
        analysis.groups.len(),
        analysis.pairs.len(),
        analysis.comparisons,
        analysis.possible_pairs
    )
    .expect("writing to String cannot fail");

    if analysis.groups.is_empty() {
        html.push_str(
            r#"<section class="empty"><h2>没有发现相似图片组</h2>
<p>可以适当增大 <code>--max-distance</code> 或降低 <code>--min-score</code> 后再试。</p></section>"#,
        );
    }

    for (group_number, group) in analysis.groups.iter().enumerate() {
        let recommended = recommended_index(group, &scan.records).unwrap_or(group[0]);
        writeln!(
            html,
            r#"<section class="group"><h2>第 {} 组 <span class="score">({} 张图片)</span></h2><div class="cards">"#,
            group_number + 1,
            group.len()
        )
        .expect("writing to String cannot fail");

        for &index in group {
            let record = &scan.records[index];
            let similarity = compare_records(&scan.records[recommended], record);
            append_card(&mut html, record, index == recommended, similarity.score);
        }
        html.push_str("</div></section>");
    }

    if !scan.warnings.is_empty() {
        write!(
            html,
            r#"<section class="group"><h2>跳过的文件</h2><p>{} 个文件无法正常解码。</p></section>"#,
            scan.warnings.len()
        )
        .expect("writing to String cannot fail");
    }

    write!(
        html,
        r#"<section class="group"><h2>运行参数</h2>
<p>最大汉明距离：{}。最低综合得分：{:.2}。</p></section>
</main></body></html>"#,
        config.max_hamming_distance, config.min_score
    )
    .expect("writing to String cannot fail");

    match output.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => fs::create_dir_all(parent)?,
        _ => {}
    }
    fs::write(output, html)?;
    Ok(())
}

fn append_card(html: &mut String, record: &ImageRecord, recommended: bool, score: f32) {
    let preview = thumbnail_data_uri(&record.path).unwrap_or_default();
    let class = if recommended {
        "card recommended"
    } else {
        "card"
    };
    let badge = if recommended {
        r#"<span class="badge">建议保留</span>"#
    } else {
        ""
    };
    write!(
        html,
        r#"<article class="{class}"><img src="{preview}" alt=""><div class="meta">
{badge}<p><strong>{}</strong></p>
<p>{} x {} &middot; {} &middot; 相似度 {:.1}%</p>
</div></article>"#,
        escape_html(&record.path.to_string_lossy()),
        record.width,
        record.height,
        human_size(record.file_size),
        score * 100.0
    )
    .expect("writing to String cannot fail");
}

fn thumbnail_data_uri(path: &Path) -> Result<String> {
    let image = image::open(path).map_err(|source| PhotoTwinError::Image {
        path: path.to_path_buf(),
        source,
    })?;
    let thumbnail = image.thumbnail(480, 340);
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 75)
        .encode_image(&thumbnail)
        .map_err(|source| PhotoTwinError::Image {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}
