use serde::{Deserialize,Serialize};
use std::time::Duration;
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(default)]
pub struct Section {pub name:String,pub source:String,pub error:String,pub entries:Vec<Entry>}
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(default)]
pub struct Entry {pub name:String,pub rows:Vec<(String,String)>}
impl Entry {pub fn row(&mut self,k:&str,v:impl ToString){self.rows.push((k.into(),v.to_string()));}}
pub fn collect()->Vec<Section>{
    let mut sections=vec![cpuid()];
    match crate::backend::run_script(include_str!("system_details.ps1"),Duration::from_secs(90)){
        Ok(s)=>match serde_json::from_str::<Vec<Section>>(&s){Ok(mut v)=>sections.append(&mut v),Err(e)=>sections.push(Section{name:"Расширенная инвентаризация".into(),source:"Windows".into(),error:format!("Ошибка формата: {e}"),..Default::default()})},
        Err(e)=>sections.push(Section{name:"Расширенная инвентаризация".into(),source:"Windows".into(),error:e,..Default::default()}),
    }sections
}
fn signature(eax:u32)->(u32,u32,u32){let base=(eax>>8)&15;let family=if base==15{base+((eax>>20)&255)}else{base};let model=((eax>>4)&15)+if base==6||base==15{((eax>>16)&15)<<4}else{0};(family,model,eax&15)}
fn cpuid()->Section{
    use std::arch::x86_64::{__cpuid,__cpuid_count};
    let mut section=Section{name:"CPUID и инструкции".into(),source:"CPUID текущего логического процессора; поддержка ОС — Rust std".into(),..Default::default()};
    // CPUID is guaranteed on the x86-64 target. Leaf bounds are checked before use.
    {
        let root=__cpuid(0);let ext=__cpuid(0x80000000).eax;
        let vendor=String::from_utf8_lossy(&[root.ebx.to_le_bytes(),root.edx.to_le_bytes(),root.ecx.to_le_bytes()].concat()).into_owned();
        let mut info=Entry{name:"Идентификация процессора".into(),..Default::default()};info.row("Производитель",&vendor);
        if ext>=0x80000004{let mut brand=Vec::new();for leaf in 0x80000002..=0x80000004{let r=__cpuid(leaf);for reg in [r.eax,r.ebx,r.ecx,r.edx]{brand.extend_from_slice(&reg.to_le_bytes());}}info.row("Название",String::from_utf8_lossy(&brand).trim_matches(char::from(0)).trim());}
        if root.eax>=1{let r=__cpuid(1);let(f,m,s)=signature(r.eax);info.row("Семейство",f);info.row("Модель",m);info.row("Степпинг",s);info.row("Сигнатура",format!("0x{:08X}",r.eax));info.row("Гипервизор CPUID",if r.ecx&(1<<31)!=0{"Обнаружен"}else{"Не обнаружен"});}
        info.row("Область", "Текущий логический CPU; кэши разных типов ядер могут отличаться");section.entries.push(info);
        let mut features=Entry{name:"Инструкции, доступные процессу".into(),..Default::default()};
        macro_rules! feature {($($n:tt),*)=>{$(features.row($n,if std::is_x86_feature_detected!($n){"Доступно"}else{"Недоступно CPU или ОС"});)*};}
        feature!("sse","sse2","sse3","ssse3","sse4.1","sse4.2","avx","avx2","fma","aes","pclmulqdq","bmi1","bmi2","popcnt","rdrand","rdseed","sha","avx512f","avx512bw","avx512vl");section.entries.push(features);
        let cache_leaf=if vendor=="GenuineIntel"&&root.eax>=4{Some(4)}else if vendor=="AuthenticAMD"&&ext>=0x8000001d{Some(0x8000001d)}else{None};
        if let Some(leaf)=cache_leaf{for i in 0..32{let r=__cpuid_count(leaf,i);let kind=r.eax&31;if kind==0{break}let line=(r.ebx&4095)as u64+1;let partitions=((r.ebx>>12)&1023)as u64+1;let ways=((r.ebx>>22)&1023)as u64+1;let sets=r.ecx as u64+1;let size=line*partitions*ways*sets;
            let mut e=Entry{name:format!("Кэш L{} · {}",(r.eax>>5)&7,match kind{1=>"данные",2=>"инструкции",3=>"общий",_=>"другой"}),..Default::default()};e.row("Объём",format!("{} КиБ",size/1024));e.row("Строка, байт",line);e.row("Ассоциативность",ways);e.row("Наборы",sets);e.row("Макс. адресуемых логических CPU на кэш",((r.eax>>14)&4095)+1);section.entries.push(e);
        }}
    }section
}
#[cfg(test)]mod tests{use super::*;
#[test]fn intel_and_amd_signature(){assert_eq!(signature(0x000B0671),(6,183,1));assert_eq!(signature(0x00A60F12),(25,97,2));}
#[test]fn native_cpuid_has_data(){let s=cpuid();assert!(s.error.is_empty());assert!(s.entries.len()>=2);assert!(s.entries[0].rows.iter().any(|(k,v)|k=="Производитель"&&!v.is_empty()));}
#[test]fn sections_roundtrip_missing(){let v:Section=serde_json::from_str(r#"{"name":"Test"}"#).unwrap();assert!(v.entries.is_empty());let e=Entry{name:"Component".into(),rows:vec![("Field".into(),"Value".into())]};let s=serde_json::to_string(&e).unwrap();assert_eq!(serde_json::from_str::<Entry>(&s).unwrap().rows[0].1,"Value");}
}
