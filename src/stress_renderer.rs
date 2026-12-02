//! Original offscreen GPU workload. This module contains no FurMark code/assets.
use eframe::glow::{self,HasContext};
use std::time::Instant;
#[derive(Default)]pub struct FrameStats{pub seconds:f64,pub current:f64,pub minimum:f64,pub maximum:f64,last:Option<Instant>,first:Option<Instant>,bucket_time:f64,bucket_frames:u64,pub history:Vec<f32>}
impl FrameStats{
 fn frame(&mut self){self.record(Instant::now());}
 fn record(&mut self,now:Instant){let first=*self.first.get_or_insert(now);self.seconds=now.duration_since(first).as_secs_f64();if let Some(last)=self.last{self.bucket_time+=now.duration_since(last).as_secs_f64();self.bucket_frames+=1;if self.bucket_time>=0.25{self.current=self.bucket_frames as f64/self.bucket_time;self.minimum=if self.minimum==0.{self.current}else{self.minimum.min(self.current)};self.maximum=self.maximum.max(self.current);self.history.push(self.current as f32);if self.history.len()>240{self.history.remove(0);}self.bucket_time=0.;self.bucket_frames=0;}}self.last=Some(now);}
 pub fn average(&self,frames:u64)->f64{if self.seconds>0.{frames.saturating_sub(1)as f64/self.seconds}else{0.}}
}

struct Target {
    draw:glow::Framebuffer, color:glow::Renderbuffer,
    resolve:Option<(glow::Framebuffer,glow::Renderbuffer)>,
}
impl Target {
    unsafe fn destroy(self,gl:&glow::Context) {
        if let Some((f,r))=self.resolve {gl.delete_framebuffer(f);gl.delete_renderbuffer(r);}
        gl.delete_framebuffer(self.draw);gl.delete_renderbuffer(self.color);
    }
}
pub struct Renderer {
    program:glow::Program,vao:glow::VertexArray,target:Option<Target>,
    pub name:String,pub frames:u64,pub pixels:[u32;2],pub samples:u32,
    pub error:String,extreme:bool,dynamic_camera:bool,
    pub stats:FrameStats,pub background:bool,pub post_fx:bool,pub check_pixels:bool,pub checked_pairs:u64,pub different_pixels:u64,reference:Vec<u8>,reference_time:f32,
    pub info:String,
}
pub fn validate_configuration(width:u32,height:u32,samples:u32,max_samples:u32)->Result<(),String>{
    if !(64..=3840).contains(&width)||!(64..=2160).contains(&height){return Err("Разрешение должно быть от 64×64 до 3840×2160 пикселей".into());}
    if ![0,2,4,8].contains(&samples){return Err("Допустимое сглаживание: выкл., 2×, 4× или 8×".into());}
    if samples>max_samples {return Err(format!("GPU поддерживает максимум {max_samples} образцов MSAA"));}
    Ok(())
}
impl Renderer {
    pub unsafe fn new(gl:&glow::Context)->Result<Self,String>{
        let program=gl.create_program()?;let mut shaders=Vec::new();
        let vertex="#version 330 core\nvoid main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0.,1.);}";
        for (kind,source) in [(glow::VERTEX_SHADER,vertex),(glow::FRAGMENT_SHADER,include_str!("stress.frag"))] {
            let shader=match gl.create_shader(kind){Ok(s)=>s,Err(e)=>{for s in shaders{gl.delete_shader(s);}gl.delete_program(program);return Err(e)}};
            gl.shader_source(shader,source.trim_start_matches('\u{feff}'));gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader){let e=gl.get_shader_info_log(shader);gl.delete_shader(shader);for s in shaders{gl.delete_shader(s);}gl.delete_program(program);return Err(e);}
            gl.attach_shader(program,shader);shaders.push(shader);
        }
        gl.link_program(program);let linked=gl.get_program_link_status(program);let log=gl.get_program_info_log(program);
        for shader in shaders {gl.detach_shader(program,shader);gl.delete_shader(shader);}
        if !linked{gl.delete_program(program);return Err(log);}
        let vao=match gl.create_vertex_array(){Ok(v)=>v,Err(e)=>{gl.delete_program(program);return Err(e)}};
        let info=format!("{} · OpenGL {} · GLSL {} · MSAA ≤ {}",gl.get_parameter_string(glow::VENDOR),gl.get_parameter_string(glow::VERSION),gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION),gl.get_parameter_i32(glow::MAX_SAMPLES));
        let mut renderer=Self{program,vao,target:None,name:gl.get_parameter_string(glow::RENDERER),frames:0,pixels:[0,0],samples:0,error:String::new(),extreme:false,dynamic_camera:true,stats:FrameStats::default(),background:true,post_fx:false,check_pixels:false,checked_pairs:0,different_pixels:0,reference:vec![],reference_time:0.,info}; if let Err(e)=renderer.configure(gl,640,360,0,false,true){renderer.destroy(gl);return Err(e);} Ok(renderer)
    }
    unsafe fn attachment(gl:&glow::Context,width:u32,height:u32,samples:u32)->Result<(glow::Framebuffer,glow::Renderbuffer),String>{
        let f=gl.create_framebuffer()?;
        let r=match gl.create_renderbuffer(){Ok(r)=>r,Err(e)=>{gl.delete_framebuffer(f);return Err(e)}};
        gl.bind_framebuffer(glow::FRAMEBUFFER,Some(f));gl.bind_renderbuffer(glow::RENDERBUFFER,Some(r));
        if samples>0{gl.renderbuffer_storage_multisample(glow::RENDERBUFFER,samples as i32,glow::RGBA8,width as i32,height as i32);}
        else{gl.renderbuffer_storage(glow::RENDERBUFFER,glow::RGBA8,width as i32,height as i32);}
        gl.framebuffer_renderbuffer(glow::FRAMEBUFFER,glow::COLOR_ATTACHMENT0,glow::RENDERBUFFER,Some(r));
        gl.draw_buffers(&[glow::COLOR_ATTACHMENT0]);
        let status=gl.check_framebuffer_status(glow::FRAMEBUFFER);
        let error=gl.get_error();
        if status!=glow::FRAMEBUFFER_COMPLETE||error!=glow::NO_ERROR {
            gl.delete_framebuffer(f);gl.delete_renderbuffer(r);
            return Err(format!("Не удалось выделить область рендера {width}×{height}, MSAA {samples} (FBO 0x{status:X}, GL 0x{error:X})"));
        }
        Ok((f,r))
    }
    pub unsafe fn configure(&mut self,gl:&glow::Context,width:u32,height:u32,samples:u32,extreme:bool,dynamic_camera:bool)->Result<(),String>{
        let max_samples=gl.get_parameter_i32(glow::MAX_SAMPLES).max(0)as u32;
        validate_configuration(width,height,samples,max_samples)?;
        let limit=gl.get_parameter_i32(glow::MAX_RENDERBUFFER_SIZE).max(0)as u32;
        if width>limit||height>limit{return Err(format!("Предельный размер области рендера GPU: {limit} пикселей"));}
        if self.pixels==[width,height]&&self.samples==samples&&self.target.is_some(){self.extreme=extreme;self.dynamic_camera=dynamic_camera;self.error.clear();return Ok(());}
        let old_draw=gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
        let old_read=gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
        let old_rb=gl.get_parameter_renderbuffer(glow::RENDERBUFFER_BINDING);
        let allocated=(||{
            let (draw,color)=Self::attachment(gl,width,height,samples)?;
            let resolve=if samples>0 {match Self::attachment(gl,width,height,0){Ok(pair)=>Some(pair),Err(e)=>{gl.delete_framebuffer(draw);gl.delete_renderbuffer(color);return Err(e)}}}else{None};
            Ok(Target{draw,color,resolve})
        })();
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER,old_draw);gl.bind_framebuffer(glow::READ_FRAMEBUFFER,old_read);gl.bind_renderbuffer(glow::RENDERBUFFER,old_rb);
        match allocated {
            Ok(target)=>{if let Some(old)=self.target.replace(target){old.destroy(gl);}self.pixels=[width,height];self.samples=samples;self.extreme=extreme;self.dynamic_camera=dynamic_camera;self.error.clear();Ok(())},
            Err(e)=>{self.error=e.clone();Err(e)}
        }
    }
    pub unsafe fn paint(&mut self,gl:&glow::Context,time:f32,render:bool){
        if !self.error.is_empty(){return;}
        let Some(target)=&self.target else{self.error="Область рендера не настроена".into();return;};
        let old_draw=gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);let old_read=gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
        let old_program=gl.get_parameter_program(glow::CURRENT_PROGRAM);let old_vao=gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
        let mut viewport=[0;4];gl.get_parameter_i32_slice(glow::VIEWPORT,&mut viewport);
        let mut scissor=[0;4];gl.get_parameter_i32_slice(glow::SCISSOR_BOX,&mut scissor);
        let flags=[glow::DEPTH_TEST,glow::CULL_FACE,glow::BLEND,glow::SCISSOR_TEST,glow::FRAMEBUFFER_SRGB,glow::MULTISAMPLE];
        let states=flags.map(|flag|gl.is_enabled(flag));
        for flag in flags {gl.disable(flag);}if self.samples>0{gl.enable(glow::MULTISAMPLE);}
        gl.bind_framebuffer(glow::FRAMEBUFFER,Some(target.draw));gl.viewport(0,0,self.pixels[0]as i32,self.pixels[1]as i32);
        gl.use_program(Some(self.program));gl.bind_vertex_array(Some(self.vao));
        gl.uniform_2_f32(gl.get_uniform_location(self.program,"u_size").as_ref(),self.pixels[0]as f32,self.pixels[1]as f32);
        let verification=self.check_pixels&&render&&(self.frames%120<2);
        let time=if verification&&self.frames%120==1{self.reference_time}else{time};
        gl.uniform_1_f32(gl.get_uniform_location(self.program,"u_time").as_ref(),time);
        gl.uniform_1_i32(gl.get_uniform_location(self.program,"u_background").as_ref(),i32::from(self.background));
        gl.uniform_1_i32(gl.get_uniform_location(self.program,"u_post_fx").as_ref(),i32::from(self.post_fx));
        gl.uniform_1_i32(gl.get_uniform_location(self.program,"u_samples").as_ref(),self.samples.max(1)as i32);
        gl.uniform_1_i32(gl.get_uniform_location(self.program,"u_extreme").as_ref(),i32::from(self.extreme));
        gl.uniform_1_i32(gl.get_uniform_location(self.program,"u_dynamic_camera").as_ref(),i32::from(self.dynamic_camera));
        if render {gl.draw_arrays(glow::TRIANGLES,0,3);}
        let source=if let Some((resolve,_))=target.resolve {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER,Some(target.draw));gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER,Some(resolve));
            gl.blit_framebuffer(0,0,self.pixels[0]as i32,self.pixels[1]as i32,0,0,self.pixels[0]as i32,self.pixels[1]as i32,glow::COLOR_BUFFER_BIT,glow::NEAREST);resolve
        }else{target.draw};
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER,Some(source));gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER,old_draw);
        if verification{
            // Repeat one identical scene frame every 120 frames and compare actual
            // resolved pixels. This detects repeatability failures, not their cause.
            let pack_flags=[glow::PACK_ROW_LENGTH,glow::PACK_SKIP_ROWS,glow::PACK_SKIP_PIXELS];let pack_values=pack_flags.map(|flag|gl.get_parameter_i32(flag));for flag in pack_flags{gl.pixel_store_i32(flag,0);}
            let old_pack=gl.get_parameter_i32(glow::PACK_ALIGNMENT);let old_buffer=gl.get_parameter_buffer(glow::PIXEL_PACK_BUFFER_BINDING);gl.bind_buffer(glow::PIXEL_PACK_BUFFER,None);gl.pixel_store_i32(glow::PACK_ALIGNMENT,1);
            let mut pixels=vec![0u8;(self.pixels[0]*self.pixels[1]*4)as usize];
            gl.read_pixels(0,0,self.pixels[0]as i32,self.pixels[1]as i32,glow::RGBA,glow::UNSIGNED_BYTE,glow::PixelPackData::Slice(Some(&mut pixels)));
            for(flag,value)in pack_flags.into_iter().zip(pack_values){gl.pixel_store_i32(flag,value);}
            gl.pixel_store_i32(glow::PACK_ALIGNMENT,old_pack);gl.bind_buffer(glow::PIXEL_PACK_BUFFER,old_buffer);
            if self.frames%120==0{self.reference=pixels;self.reference_time=time;}else if self.reference.len()==pixels.len(){self.different_pixels+=pixel_differences(&self.reference,&pixels);self.checked_pairs+=1;self.reference.clear();}
        }
        // Respect egui's clip when copying the completed offscreen image to its viewport.
        if states[3]{gl.enable(glow::SCISSOR_TEST);gl.scissor(scissor[0],scissor[1],scissor[2],scissor[3]);}
        gl.blit_framebuffer(0,0,self.pixels[0]as i32,self.pixels[1]as i32,viewport[0],viewport[1],viewport[0]+viewport[2],viewport[1]+viewport[3],glow::COLOR_BUFFER_BIT,glow::LINEAR);
        gl.finish();let error=gl.get_error();
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER,old_draw);gl.bind_framebuffer(glow::READ_FRAMEBUFFER,old_read);
        gl.viewport(viewport[0],viewport[1],viewport[2],viewport[3]);gl.scissor(scissor[0],scissor[1],scissor[2],scissor[3]);
        gl.use_program(old_program);gl.bind_vertex_array(old_vao);
        for (flag,enabled) in flags.into_iter().zip(states){if enabled{gl.enable(flag);}else{gl.disable(flag);}}
        if error==glow::NO_ERROR{if render{self.frames+=1;self.stats.frame();}}else{self.error=format!("Ошибка OpenGL: 0x{error:X}");}
    }
    pub fn reset(&mut self){self.frames=0;self.stats=FrameStats::default();self.checked_pairs=0;self.different_pixels=0;self.reference.clear();}
    pub unsafe fn destroy(&mut self,gl:&glow::Context){if let Some(target)=self.target.take(){target.destroy(gl);}gl.delete_program(self.program);gl.delete_vertex_array(self.vao);}
}
fn pixel_differences(a:&[u8],b:&[u8])->u64{a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a,b)|a[..3].iter().zip(&b[..3]).any(|(a,b)|a.abs_diff(*b)>2)).count()as u64}
#[cfg(test)]mod tests {
 use super::*;
 #[test]fn configuration_limits(){assert!(validate_configuration(1280,720,0,8).is_ok());assert!(validate_configuration(3840,2160,8,8).is_ok());assert!(validate_configuration(0,720,0,8).is_err());assert!(validate_configuration(3841,2160,0,8).is_err());assert!(validate_configuration(1920,1080,8,4).is_err());assert!(validate_configuration(1920,1080,3,8).is_err());}
 #[test]fn detects_pixel_changes_without_alpha_noise(){assert_eq!(pixel_differences(&[10,20,30,255,1,2,3,255],&[12,20,30,0,9,2,3,255]),1);}
 #[test]fn fps_excludes_window_startup_and_tracks_intervals(){let mut s=FrameStats::default();let t=Instant::now();s.record(t);for i in 1..=4{s.record(t+std::time::Duration::from_millis(i*125));}assert!((s.average(5)-8.).abs()<0.01);assert_eq!(s.minimum,8.);assert_eq!(s.maximum,8.);s.record(t+std::time::Duration::from_millis(1000));assert_eq!(s.minimum,2.);assert_eq!(s.maximum,8.);}
}

