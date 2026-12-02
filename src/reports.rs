use crate::backend::Inventory;
use std::path::{Path,PathBuf};
pub enum Format{Html,Csv,Xml}
fn escape(s:&str)->String{s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;").replace('"',"&quot;").replace('\'',"&apos;")}
fn cell(s:&str)->String{let s=if s.trim_start().starts_with(['=','+','-','@']){format!("'{s}")}else{s.into()};format!("\"{}\"",s.replace('"',"\"\""))}
fn render(inv:&Inventory,format:&Format)->String{
 let rows=crate::hardware_details::export_rows(inv);
 match format{
 Format::Csv=>{let mut out=String::from("\u{feff}section,device,field,value\r\n");for(g,e,k,v)in rows{out.push_str(&format!("{},{},{},{}\r\n",cell(&g),cell(&e),cell(&k),cell(&v)));}out},
 Format::Xml=>{let mut out=format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<linea version=\"{}\" collectedAt=\"{}\">\n",env!("CARGO_PKG_VERSION"),escape(&inv.collected_at));for(g,e,k,v)in rows{out.push_str(&format!("  <property section=\"{}\" device=\"{}\" name=\"{}\">{}</property>\n",escape(&g),escape(&e),escape(&k),escape(&v)));}out.push_str("</linea>\n");out},
 Format::Html=>{let mut out=format!(r#"<!doctype html><html lang="ru"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Линия · паспорт компьютера</title><style>body{{margin:0;background:#f5f6f8;color:#18202e;font:15px/1.6 system-ui,sans-serif}}main{{max-width:1080px;margin:auto;padding:36px 22px}}header{{margin-bottom:28px}}h1{{font-size:30px;font-weight:600;margin:0}}h2{{font-size:20px;font-weight:500;margin:0 0 12px}}h3{{font-size:16px;font-weight:500;color:#1759e8;margin:24px 0 8px}}p{{color:#626b7c}}section{{background:#fff;border-radius:14px;padding:24px;margin:18px 0;break-inside:avoid}}table{{width:100%;border-collapse:collapse;table-layout:fixed}}td{{padding:9px 10px;border-bottom:1px solid #e8ebf0;vertical-align:top;overflow-wrap:anywhere;white-space:pre-wrap}}td:first-child{{width:34%;color:#626b7c}}@media print{{body{{background:white}}main{{padding:0}}section{{border:1px solid #ddd}}}}</style><main><header><h1>Линия · паспорт компьютера</h1><p>Собрано: {} · версия {}</p><p>Снимок источников Windows и аппаратных модулей. «Нет сведений» не означает неисправность или отсутствие устройства.</p></header>"#,escape(&inv.collected_at),env!("CARGO_PKG_VERSION"));
 let mut last_group=String::new();let mut last_entry=String::new();let mut open=false;
 for(g,e,k,v)in rows{if g!=last_group{if open{out.push_str("</table></section>");}out.push_str(&format!("<section><h2>{}</h2><h3>{}</h3><table>",escape(&g),escape(&e)));last_group=g;last_entry=e;open=true;}else if e!=last_entry{out.push_str(&format!("</table><h3>{}</h3><table>",escape(&e)));last_entry=e;}out.push_str(&format!("<tr><td>{}</td><td>{}</td></tr>",escape(&k),escape(&v)));}
 if open{out.push_str("</table></section>");}out.push_str("<footer><p>Источник отчёта — Линия. Данные не отправляются в сеть.</p></footer></main></html>");out}
 }
}
pub fn save(inv:&Inventory,format:Format,dir:&Path)->Result<PathBuf,String>{std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;let extension=match format{Format::Html=>"html",Format::Csv=>"csv",Format::Xml=>"xml"};let time=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();let path=dir.join(format!("linea-{time}.{extension}"));std::fs::write(&path,render(inv,&format)).map_err(|e|e.to_string())?;Ok(path)}
#[cfg(test)]mod tests{use super::*;
#[test]fn html_and_xml_escape_device_text(){let mut inv=Inventory::default();inv.cpu.push(serde_json::json!({"Name":"<script>\"&"}));for f in [Format::Html,Format::Xml]{let s=render(&inv,&f);assert!(!s.contains("<script>"));assert!(s.contains("&lt;script&gt;"));}}
#[test]fn csv_formula_and_quotes(){assert_eq!(cell(" =SUM(A1)"),"\"' =SUM(A1)\"");assert_eq!(cell("a\"b"),"\"a\"\"b\"");}
}
