use crate::{backend::{Device,Inventory},widgets::Icon};
pub struct Kind{pub name:&'static str,pub description:&'static str,pub icon:Icon}
pub fn classify(d:&Device)->Kind{
    let c=d.class.to_lowercase();let n=d.name.to_lowercase();
    let (name,description,icon)=match c.as_str(){
        "display"=>("Видеокарта","Отвечает за изображение, игры и графические приложения.",Icon::Gpu),
        "monitor"=>("Монитор","Экран и поддерживаемые режимы изображения.",Icon::Pc),
        "processor"=>("Процессор","Вычислительная часть компьютера. Базовым драйвером управляет Windows.",Icon::Cpu),
        "net"=>("Интернет и сеть","Подключение к интернету или виртуальный сетевой адаптер.",Icon::Network),
        "bluetooth"=>("Bluetooth","Беспроводное подключение наушников, мышей и других устройств.",Icon::Bluetooth),
        "media"|"audioendpoint"|"audioendpoints"|"audioprocessingobject"=>("Звук","Динамики, микрофоны и обработка звука.",Icon::Audio),
        "usb"|"usbdevice"=>("USB и подключения","USB-порты, концентраторы и подключённые устройства.",Icon::Usb),
        "keyboard"=>("Клавиатура","Ввод текста и горячие клавиши.",Icon::Keyboard),
        "mouse"=>("Мышь и тачпад","Управление указателем и жестами.",Icon::Mouse),
        "camera"|"image"=>("Камера и сканер","Съёмка изображения или сканирование документов.",Icon::Camera),
        "printer"|"printqueue"|"pnpprinters"=>("Принтер","Печать документов, включая виртуальные принтеры.",Icon::Printer),
        "diskdrive"|"hdc"|"scsiadapter"|"storage"|"storagevolume"|"volume"|"volumesnapshot"|"cdrom"=>("Диски и хранение","Накопители и компоненты, через которые Windows читает файлы.",Icon::Disk),
        "battery"=>("Питание и батарея","Аккумулятор и управление питанием компьютера.",Icon::Battery),
        "securitydevices"|"biometric"|"smartcardreader"|"smartcard"=>("Безопасность","Защита компьютера, биометрия или смарт-карты.",Icon::Shield),
        "firmware"|"system"=>("Материнская плата","Встроенные компоненты платы: связь между процессором, портами и устройствами.",Icon::Board),
        "computer"=>("Компьютер","Базовая конфигурация оборудования Windows.",Icon::Pc),
        "softwarecomponent"|"softwaredevice"=>("Служебный компонент","Программная часть оборудования или системная служба Windows.",Icon::Settings),
        "hidclass" if n.contains("keyboard")||n.contains("клавиат")=>("Клавиатура","Клавиатура и дополнительные функции клавиш.",Icon::Keyboard),
        "hidclass" if n.contains("mouse")||n.contains("мыш")||n.contains("touchpad")=>("Мышь и тачпад","Указатель, кнопки и жесты.",Icon::Mouse),
        "hidclass"=>("Устройства ввода","Кнопки, контроллеры, сенсорные панели и другие средства управления.",Icon::Device),
        "wpd"=>("Портативное устройство","Телефон, плеер или другое подключённое устройство.",Icon::Device),
        _ if n.contains("bluetooth")=>("Bluetooth","Компонент беспроводного подключения.",Icon::Bluetooth),
        _=>("Другое устройство","Windows не сообщила точный тип. Название и сведения доступны ниже.",Icon::Device),
    };Kind{name,description,icon}
}
fn oem(inv:&Inventory)->Option<(&'static str,&'static str)>{
    let names=inv.computer.iter().chain(&inv.board).filter_map(|v|v["Manufacturer"].as_str()).collect::<Vec<_>>().join(" ").to_lowercase();
    if names.contains("dell"){Some(("Поддержка Dell","https://www.dell.com/support/home/"))}else if names.contains("lenovo"){Some(("Поддержка Lenovo","https://pcsupport.lenovo.com/"))}else if names.contains("hewlett")||names.split_whitespace().any(|x|x=="hp"){Some(("Поддержка HP","https://support.hp.com/drivers"))}else if names.contains("asus"){Some(("Поддержка ASUS","https://www.asus.com/support/download-center/"))}else if names.contains("micro-star")||names.contains("msi"){Some(("Поддержка MSI","https://www.msi.com/support"))}else if names.contains("gigabyte"){Some(("Поддержка GIGABYTE","https://www.gigabyte.com/Support"))}else if names.contains("acer"){Some(("Поддержка Acer","https://www.acer.com/support/drivers-and-manuals"))}else{None}
}
pub fn support(d:&Device,inv:&Inventory)->Option<(&'static str,&'static str)>{
    if ["processor","computer","softwaredevice","volume","volumesnapshot"].contains(&d.class.to_lowercase().as_str()){return None}
    if d.class.eq_ignore_ascii_case("System")||d.class.eq_ignore_ascii_case("Firmware"){if let Some(oem)=oem(inv){return Some(oem)}}
    let s=format!("{} {} {}",d.name,d.provider,d.manufacturer).to_lowercase();
    if s.contains("nvidia"){Some(("Подбор NVIDIA","https://www.nvidia.com/en-us/drivers/"))}else if s.contains("intel"){Some(("Помощник Intel","https://www.intel.com/content/www/us/en/support/detect.html"))}else if s.contains("amd")||s.contains("radeon")||s.contains("advanced micro devices"){Some(("Автоподбор AMD","https://www.amd.com/en/support/download/drivers.html"))}else if s.contains("realtek")&&["media","net"].contains(&d.class.to_lowercase().as_str()){oem(inv)}else{None}
}
#[cfg(test)]mod tests{use super::*;#[test]fn class_overrides_vendor_name(){let d=Device{class:"MEDIA".into(),name:"NVIDIA High Definition Audio".into(),..Default::default()};assert_eq!(classify(&d).icon,Icon::Audio);assert_eq!(classify(&Device{class:"Net".into(),name:"Intel Wireless".into(),..Default::default()}).icon,Icon::Network);}#[test]fn unknown_is_not_guessed_to_be_chipset(){assert_eq!(classify(&Device::default()).icon,Icon::Device);}#[test]fn motherboard_uses_oem_support(){let inv=Inventory{board:vec![serde_json::json!({"Manufacturer":"Micro-Star International"})],..Default::default()};let d=Device{class:"System".into(),provider:"Intel".into(),..Default::default()};assert_eq!(support(&d,&inv).unwrap().0,"Поддержка MSI");}}
