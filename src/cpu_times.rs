//! Processor time deltas, independent of PDH's formatted rate calculations.
//! https://learn.microsoft.com/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation
use windows_sys::Win32::System::Threading::{GetActiveProcessorCount,GetActiveProcessorGroupCount};
#[repr(C)]#[derive(Clone,Copy,Default)]struct Times{idle:i64,kernel:i64,user:i64,dpc:i64,interrupt:i64,interrupt_count:u32}
#[link(name="ntdll")]extern "system"{fn NtQuerySystemInformation(class:u32,buffer:*mut std::ffi::c_void,size:u32,returned:*mut u32)->i32;}
fn snapshot()->Option<Vec<Times>>{unsafe{
    // Do not mislabel one processor group as the whole machine.
    if GetActiveProcessorGroupCount()!=1{return None}
    let count=GetActiveProcessorCount(0)as usize;if count==0||count>64{return None}
    let mut values=vec![Times::default();count];let mut bytes=0;
    if NtQuerySystemInformation(8,values.as_mut_ptr().cast(),(count*std::mem::size_of::<Times>())as u32,&mut bytes)<0||bytes as usize!=count*std::mem::size_of::<Times>(){return None}
    Some(values)
}}
fn delta(old:Times,new:Times,elapsed:u64)->Option<(u64,u64)>{
    // Windows can revise idle and kernel by the same amount on parked cores.
    // Busy time remains valid; use a monotonic wall-time interval as denominator.
    let active=|t:Times|t.kernel.checked_sub(t.idle)?.checked_add(t.user);
    let busy=u64::try_from(active(new)?.checked_sub(active(old)?)?).ok()?;
    if elapsed<1_000_000||busy>elapsed.checked_add(200_000)?{return None}
    // Account for up to one scheduler tick of time-accounting quantization.
    Some((busy.min(elapsed),elapsed))
}
#[derive(Default)]pub struct CpuTimes{previous:Option<(std::time::Instant,Vec<Times>)>}
impl CpuTimes{pub fn read(&mut self)->Option<(Option<f32>,Vec<(String,Option<f32>)>)>{
    let Some(next)=snapshot()else{self.previous=None;return None};
    let now=std::time::Instant::now();let (before,old)=self.previous.replace((now,next.clone()))?;if old.len()!=next.len(){return None}
    let elapsed=u64::try_from(now.duration_since(before).as_nanos()/100).ok()?;
    let mut busy=0u64;let mut total=0u64;let mut complete=true;
    let threads=old.into_iter().zip(next).enumerate().map(|(i,(a,b))|{let v=delta(a,b,elapsed).map(|(b,t)|{busy+=b;total+=t;100.*b as f64/t as f64});if v.is_none(){complete=false}(format!("0,{i}"),v.map(|v|v as f32))}).collect();
    Some((if complete&&total>0{Some((100.*busy as f64/total as f64)as f32)}else{None},threads))
}}
#[cfg(test)]mod tests{use super::*;
#[test]fn accounts_for_idle_in_kernel(){let a=Times{idle:100,kernel:200,user:50,..Default::default()};let b=Times{idle:160,kernel:300,user:150,..Default::default()};assert_eq!(delta(a,b,5_000_000),Some((140,5_000_000)));assert_eq!(std::mem::size_of::<Times>(),48);}
#[test]fn rejects_resets_and_invalid_intervals(){let a=Times{idle:20,kernel:30,user:10,..Default::default()};assert_eq!(delta(a,a,0),None);assert_eq!(delta(a,Times::default(),5_000_000),None);assert_eq!(delta(Times::default(),Times{idle:100,kernel:10,..Default::default()},5_000_000),None);}
#[test]fn idle_correction_does_not_drop_real_busy_time(){let a=Times{idle:9_000_000,kernel:10_000_000,user:1_000_000,..Default::default()};let b=Times{idle:7_000_000,kernel:8_000_000,user:1_500_000,..Default::default()};assert_eq!(delta(a,b,5_000_000),Some((500_000,5_000_000)));assert_eq!(delta(a,Times{user:9_000_000,..b},5_000_000),None);}
}
