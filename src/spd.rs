//! DDR5 SPD snapshots on Intel I801. Never writes EEPROM, profiles or protection bits.
use crate::system_details::{Section,Entry};
use windows_sys::Win32::{Foundation::{CloseHandle,WAIT_OBJECT_0,WAIT_ABANDONED},System::Threading::{CreateMutexW,WaitForSingleObject,ReleaseMutex}};
use std::time::{Instant,Duration};
struct BusLock(windows_sys::Win32::Foundation::HANDLE);
impl BusLock{fn acquire()->Result<Self,String>{let name:Vec<u16>="Global\\Access_SMBUS.HTP.Method\0".encode_utf16().collect();unsafe{let h=CreateMutexW(std::ptr::null(),0,name.as_ptr());if h.is_null(){return Err("Нет доступа к межпрограммной блокировке SMBus".into())}let status=WaitForSingleObject(h,1000);if status!=WAIT_OBJECT_0&&status!=WAIT_ABANDONED{CloseHandle(h);return Err("SMBus занят другой программой; повторите проверку позже".into())}Ok(Self(h))}}}
impl Drop for BusLock{fn drop(&mut self){unsafe{ReleaseMutex(self.0);CloseHandle(self.0);}}}
fn crc16(data:&[u8])->u16{let mut crc=0u16;for &b in data{crc^=(b as u16)<<8;for _ in 0..8{crc=if crc&0x8000!=0{(crc<<1)^0x1021}else{crc<<1};}}crc}
fn decode(address:u8,bytes:&[u8])->Result<Entry,String>{
    if bytes.len()!=1024||bytes[2]!=0x12{return Err("Снимок не является полным SPD DDR5".into())}
    let expected=u16::from_le_bytes([bytes[510],bytes[511]]);if crc16(&bytes[..510])!=expected{return Err("CRC базового блока SPD не совпадает; характеристики не интерпретируются".into())}
    let part=String::from_utf8_lossy(&bytes[521..551]).trim_matches(char::from(0)).trim().to_string();let mut e=Entry{name:if part.is_empty(){format!("DDR5 · SMBus 0x{address:02X}")}else{format!("{part} · 0x{address:02X}")},..Default::default()};
    e.row("Адрес SMBus",format!("0x{address:02X}; не номер слота платы"));e.row("Тип памяти","DDR5");e.row("Артикул SPD",part);e.row("Ревизия SPD",format!("{}.{}",bytes[1]>>4,bytes[1]&15));e.row("CRC базового блока","Проверена");e.row("Тип модуля",match bytes[3]&15{1=>"RDIMM",2=>"UDIMM",3=>"SO-DIMM",4=>"LRDIMM",_=>"Другой тип (не декодирован)"});
    e.row("Производитель модуля · JEP106",format!("{:02X} {:02X}",bytes[512],bytes[513]));e.row("Производитель DRAM · JEP106",format!("{:02X} {:02X}",bytes[552],bytes[553]));
    for(offset,label)in [(20,"tCK AVG min"),(22,"tCK AVG max"),(30,"tAA min"),(32,"tRCD min"),(34,"tRP min"),(36,"tRAS min"),(38,"tRC min"),(40,"tWR min")]{let ps=u16::from_le_bytes([bytes[offset],bytes[offset+1]]);e.row(label,if ps>0{format!("{:.3} нс",ps as f64/1000.)}else{"Не сообщено".into()});}
    e.row("Профили разгона","Этот декодер показывает базовый блок JEDEC; таблицы XMP/EXPO ещё не декодируются");e.row("Текущие тайминги","Не определяются из SPD: это паспорт модуля, а не состояние контроллера памяти");Ok(e)
}
fn read_module(bus:&crate::spd_bus::Reader,address:u8,deadline:Instant)->Result<Vec<u8>,String>{read_with(address,deadline,|command,write|bus.transfer(address,command,write))}
fn read_with(_address:u8,deadline:Instant,transfer:impl Fn(u8,Option<u8>)->Result<u8,String>)->Result<Vec<u8>,String>{
    // Identification occurs before the only permitted control-register write.
    if transfer(0,None)?!=0x51||transfer(1,None)?!=0x18{return Err("Устройство не подтверждено как SPD5118".into())}
    let saved=transfer(0x0B,None)?;
    if saved&0xF0!=0{return Err("Неизвестный режим SPD5118; чтение не выполняется".into())}
    let result=(||{let mut data=vec![0u8;1024];for page in 0..8{if Instant::now()>deadline{return Err("Превышено время чтения SPD".into())}transfer(0x0B,Some(page as u8))?;for offset in 0..128{if Instant::now()>deadline{return Err("Превышено время чтения SPD".into())}data[page*128+offset]=transfer(0x80+offset as u8,None)?;}}Ok(data)})();
    // Restore legacy addressing mode and page even after a failed transfer.
    let restored=transfer(0x0B,Some(saved));if let Err(e)=restored{return Err(format!("Не удалось восстановить страницу SPD: {e}"))}result
}
pub fn collect()->Section{
    let mut section=Section{name:"SPD · DDR5".into(),source:"Intel I801 / SPD5118 · PawnIO · CRC16 · чтение EEPROM".into(),..Default::default()};
    if !crate::background::is_admin(){section.error="Для прямого чтения SPD нужны права администратора".into();return section}
    let result=(||->Result<(),String>{let _lock=BusLock::acquire()?;let bus=crate::spd_bus::Reader::open()?;let deadline=Instant::now()+Duration::from_secs(20);for address in 0x50..=0x57{
        if Instant::now()>deadline{return Err("Превышено время опроса SPD".into())}
        // Missing devices are expected; do not write to unidentified I2C slaves.
        if bus.transfer(address,0,None).ok()!=Some(0x51)||bus.transfer(address,1,None).ok()!=Some(0x18){continue}
        match read_module(&bus,address,deadline).and_then(|b|decode(address,&b)){Ok(e)=>section.entries.push(e),Err(e)=>{let mut item=Entry{name:format!("SPD 0x{address:02X} · недоступно"),..Default::default()};item.row("Ошибка чтения",e);section.entries.push(item);}}
    }if section.entries.is_empty(){return Err("Совместимые SPD5118 на Intel I801 не обнаружены. DDR4 и другие контроллеры пока не поддерживаются.".into())}Ok(())})();
    if let Err(e)=result{section.error=e}section
}
#[cfg(test)]mod tests{use super::*;
#[test]fn page_restored_after_read_failure(){use std::cell::RefCell;let writes=RefCell::new(Vec::new());let r=read_with(0x50,Instant::now()+Duration::from_secs(1),|cmd,write|{if let Some(v)=write{writes.borrow_mut().push(v);return Ok(0)}match cmd{0=>Ok(0x51),1=>Ok(0x18),0x0B=>Ok(3),_=>Err("read failed".into())}});assert!(r.is_err());assert_eq!(*writes.borrow(),vec![0,3]);}
#[test]fn no_write_before_hub_identification(){let r=read_with(0x50,Instant::now()+Duration::from_secs(1),|_,write|{assert!(write.is_none());Ok(0)});assert!(r.is_err());}
#[test]fn standard_crc(){assert_eq!(crc16(b"123456789"),0x31C3);}
#[test]fn rejects_corrupt_or_other_generation(){assert!(decode(0x50,&[0;512]).is_err());assert!(decode(0x50,&[0;1024]).is_err());let mut b=[0u8;1024];b[2]=0x12;assert!(decode(0x50,&b).is_err());let crc=crc16(&b[..510]).to_le_bytes();b[510..512].copy_from_slice(&crc);assert!(decode(0x50,&b).is_ok());b[20]=1;assert!(decode(0x50,&b).is_err());}
}
